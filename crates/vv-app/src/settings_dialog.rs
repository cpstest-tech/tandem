//! File → Settings modal dialog.

use std::borrow::Cow;
use std::path::PathBuf;

use vv_media::audio_file::AudioFileFormat;
use vv_media::proxy::ProxyQuality;

use crate::ai_sequence::Provider;
use crate::ai_sequence::availability::{Probe, ProviderHealth};
use crate::i18n::Language;
use crate::properties_panel::preview_combo;
use crate::settings::{Action, Keymap, Settings, Shortcut};
use crate::{theme, ui_kit};

const MODAL_SIZE: egui::Vec2 = egui::vec2(920.0, 620.0);
const SIDEBAR_WIDTH: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    General,
    Playback,
    Recording,
    Integrations,
    AiProviders,
    Models,
    Shortcuts,
}

impl Section {
    pub(crate) const ALL: [Section; 7] = [
        Section::General,
        Section::Playback,
        Section::Recording,
        Section::AiProviders,
        Section::Models,
        Section::Integrations,
        Section::Shortcuts,
    ];

    fn title(self) -> Cow<'static, str> {
        match self {
            Section::General => t!("settings.section_general"),
            Section::Playback => t!("settings.section_playback"),
            Section::Recording => t!("settings.section_recording"),
            Section::AiProviders => t!("settings.section_ai"),
            Section::Models => t!("settings.section_models"),
            Section::Integrations => t!("settings.section_integrations"),
            Section::Shortcuts => t!("settings.section_shortcuts"),
        }
    }

    fn icon(self) -> ui_kit::IconFn {
        match self {
            Section::General => ui_kit::icons::gear,
            Section::Playback => ui_kit::icons::play,
            Section::Recording => ui_kit::icons::mic,
            Section::AiProviders => ui_kit::icons::spark,
            Section::Models => ui_kit::icons::sliders,
            Section::Integrations => ui_kit::icons::link,
            Section::Shortcuts => ui_kit::icons::sliders,
        }
    }
}

/// Shortcut waiting for the next key: replaces the `slot`-th one, or is
/// appended if `None`.
#[derive(Debug, Clone, Copy)]
struct Capture {
    action: Action,
    slot: Option<usize>,
}

pub struct SettingsDialog {
    /// MCP is on for this run whatever the setting (`--mcp`).
    pub mcp_forced: bool,
    section: Section,
    capture: Option<Capture>,
    notice: Option<String>,
    /// Asked once per opening: listing the devices is slow on some hosts.
    input_devices: Vec<String>,
    /// The formats this FFmpeg can write, asked once like the devices.
    recording_formats: Vec<AudioFileFormat>,
    /// Saved key lives in its own owner-only file; draft is separate so saved keys stay masked.
    gemini_saved_key: String,
    gemini_draft: String,
    gemini_editing: bool,
    gemini_notice: Option<(ui_kit::Tone, String)>,
    ai_models: Vec<String>,
    ai_models_attempted: bool,
    ai_custom_model: bool,
    ai_model_request: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,
    ai_model_error: Option<String>,
    ai_probe: Option<Probe>,
    ai_status: Vec<(Provider, ProviderHealth)>,
    runtime_custom_open: bool,
}

pub struct SettingsDialogResponse {
    pub open: bool,
    pub changed: bool,
    /// The folder of the takes must be chosen with the system dialog.
    pub pick_recording_dir: bool,
    pub pick_models_dir: bool,
    pub gemini_key_changed: bool,
}

impl SettingsDialog {
    pub fn new(section: Section) -> Self {
        let saved = crate::ai_clips::load_key().unwrap_or_default();
        let trimmed = saved.trim().to_owned();
        Self {
            mcp_forced: false,
            section,
            capture: None,
            notice: None,
            input_devices: vv_audio::recorder::input_device_names(),
            recording_formats: AudioFileFormat::available(),
            gemini_editing: trimmed.is_empty(),
            gemini_saved_key: trimmed,
            gemini_draft: String::new(),
            gemini_notice: None,
            ai_models: Vec::new(),
            ai_models_attempted: false,
            ai_custom_model: false,
            ai_model_request: None,
            ai_model_error: None,
            ai_probe: None,
            ai_status: Vec::new(),
            runtime_custom_open: false,
        }
    }

    /// While waiting for a key, global shortcuts must be suspended.
    pub fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    pub fn show(&mut self, ctx: &egui::Context, settings: &mut Settings) -> SettingsDialogResponse {
        let mut response = SettingsDialogResponse {
            open: true,
            changed: false,
            pick_recording_dir: false,
            pick_models_dir: false,
            gemini_key_changed: false,
        };
        response.changed |= self.capture_key(ctx, &mut settings.keymap);

        let title = t!("settings.title").into_owned();
        ui_kit::modal_shell_custom(
            ctx,
            "settings_window",
            &title,
            MODAL_SIZE,
            &mut response.open,
            None,
            |ui| {
                let full = ui.max_rect();
                let sidebar_w = SIDEBAR_WIDTH.min((full.width() * 0.34).max(148.0));
                let sidebar_rect = full.with_max_x(full.left() + sidebar_w);
                let content_rect = full.with_min_x(sidebar_rect.right());

                // Sidebar surface.
                ui.painter().rect_filled(
                    sidebar_rect,
                    egui::CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: theme::RADIUS_MODAL as u8,
                        se: 0,
                    },
                    theme::BG_WINDOW,
                );
                ui.painter().vline(
                    sidebar_rect.right(),
                    sidebar_rect.y_range(),
                    egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
                );

                let mut s_ui = ui.new_child(egui::UiBuilder::new().max_rect(sidebar_rect));
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(theme::SPACE_3 as i8))
                    .show(&mut s_ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::SPACE_1;
                        for section in Section::ALL {
                            if sidebar_nav_item(ui, self.section == section, section).clicked() {
                                self.section = section;
                            }
                        }
                    });

                // Scrollable content area.
                let mut c_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
                c_ui.set_clip_rect(content_rect.intersect(ui.clip_rect()));
                egui::ScrollArea::vertical()
                    .id_salt(("settings_content", self.section as u8))
                    .auto_shrink([false, false])
                    .show(&mut c_ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(theme::SPACE_5 as i8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                match self.section {
                                    Section::General => {
                                        response.changed |= general_section(ui, settings);
                                    }
                                    Section::Playback => {
                                        response.changed |= playback_section(ui, settings);
                                    }
                                    Section::Recording => {
                                        let (changed, pick) = recording_section(
                                            ui,
                                            settings,
                                            &self.input_devices,
                                            &self.recording_formats,
                                        );
                                        response.changed |= changed;
                                        response.pick_recording_dir |= pick;
                                    }
                                    Section::AiProviders => {
                                        let (changed, pick, key_changed) =
                                            self.ai_section(ui, settings);
                                        response.changed |= changed;
                                        response.pick_models_dir |= pick;
                                        response.gemini_key_changed |= key_changed;
                                    }
                                    Section::Models => {
                                        crate::models_manager::show_models_section(ui);
                                    }
                                    Section::Integrations => {
                                        response.changed |=
                                            integrations_section(ui, settings, self.mcp_forced);
                                    }
                                    Section::Shortcuts => {
                                        response.changed |=
                                            self.shortcuts_section(ui, &mut settings.keymap);
                                    }
                                }
                            });
                    });
            },
        );
        if !response.open {
            self.capture = None;
        }
        response
    }

    fn ai_section(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> (bool, bool, bool) {
        let mut changed = false;
        let mut pick_models_dir = false;
        let mut key_changed = false;

        if self.ai_status.is_empty() && self.ai_probe.is_none() {
            self.ai_probe = Some(Probe::start());
        }
        if let Some(statuses) = self.ai_probe.as_ref().and_then(Probe::poll) {
            self.ai_status = statuses;
            self.ai_probe = None;
        }
        if let Some(result) = self
            .ai_model_request
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.ai_model_request = None;
            match result {
                Ok(models) => {
                    self.ai_models = models;
                    self.ai_model_error = None;
                }
                Err(error) => self.ai_model_error = Some(error),
            }
        }
        // Auto-load Gemini models once when the user opens Gemini config with a saved key.
        if settings.ai_provider == Provider::Gemini
            && self.has_gemini_key()
            && !self.ai_models_attempted
            && self.ai_model_request.is_none()
        {
            self.start_gemini_model_fetch();
        }
        if self.ai_probe.is_some() || self.ai_model_request.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(150));
        }

        // Header.
        section_page_header(
            ui,
            &t!("settings.section_ai"),
            Some(&t!("settings.ai_subtitle")),
        );
        ui.add_space(theme::SPACE_5);

        // Step 1: Content generator cards.
        ui_kit::section_header(ui, &t!("settings.ai_step1"), |ui| {
            if self.ai_probe.is_some() {
                ui.label(
                    egui::RichText::new(t!("settings.ai_checking"))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.spinner();
            } else if ui_kit::ghost_button(ui, t!("settings.ai_recheck")).clicked() {
                self.ai_probe = Some(Probe::start());
            }
        });
        ui.add_space(theme::SPACE_2);

        let providers = ordered_providers();
        let gap = theme::SPACE_2;
        let row_w = ui.available_width();
        let col_w = ((row_w - gap) * 0.5).max(160.0);
        let card_h = 68.0;
        for row in providers.chunks(2) {
            let (row_rect, _) =
                ui.allocate_exact_size(egui::vec2(row_w, card_h), egui::Sense::hover());
            for (col, &provider) in row.iter().enumerate() {
                let card_rect = egui::Rect::from_min_size(
                    egui::pos2(row_rect.left() + col as f32 * (col_w + gap), row_rect.top()),
                    egui::vec2(col_w, card_h),
                );
                let selected = settings.ai_provider == provider;
                let health = self
                    .ai_status
                    .iter()
                    .find(|(p, _)| *p == provider)
                    .map(|(_, h)| h);
                let mut cell_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("ai_provider_card", provider.id()))
                        .max_rect(card_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                let resp = ui_kit::selectable_card(&mut cell_ui, selected, theme::SPACE_3, |ui| {
                    let inner_w = ui.available_width();
                    ui.horizontal(|ui| {
                        let name_w = (inner_w - 118.0).max(72.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(name_w, 20.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(provider.label())
                                            .size(theme::FONT_SECTION)
                                            .strong()
                                            .color(theme::TEXT_PRIMARY),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            provider_health_pill(ui, health);
                        });
                    });
                    ui.add_space(theme::SPACE_1);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(provider_description(provider))
                                .size(theme::FONT_BODY)
                                .color(theme::TEXT_SECONDARY),
                        )
                        .truncate()
                        .selectable(false),
                    );
                });
                if resp.clicked() && !selected {
                    let previous_provider = settings.ai_provider;
                    settings.ai_provider = provider;
                    settings.remember_ai_model_on_provider_change(previous_provider);
                    self.ai_custom_model = false;
                    changed = true;
                }
            }
            ui.add_space(gap);
        }

        ui.add_space(theme::SPACE_3);

        // Step 2: Active provider setup card.
        let step2_title = t!("settings.ai_step2", provider = settings.ai_provider.label());
        ui.label(
            egui::RichText::new(step2_title)
                .size(theme::FONT_SECTION)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.add_space(theme::SPACE_2);

        ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
            // Model selector row.
            changed |= self.model_selector_row(ui, settings);

            ui.add_space(theme::SPACE_3);
            hairline(ui);
            ui.add_space(theme::SPACE_3);

            // Single shared Gemini API key row.
            let (kc, re_probe) = self.gemini_key_row(ui);
            key_changed |= kc;
            if re_probe {
                self.ai_probe = Some(Probe::start());
                self.ai_models_attempted = false;
                self.ai_models.clear();
                self.ai_model_error = None;
            }

            ui.add_space(theme::SPACE_3);
            hairline(ui);
            ui.add_space(theme::SPACE_3);

            // Billing policy row (preserves ai_free_only, ai_free_key_identity, ai_allow_api).
            changed |= sequence_api_section(ui, settings);
        });

        ui.add_space(theme::SPACE_4);

        // Step 3: Advanced settings & local paths (closed by default).
        let runtime_overridden = !settings.ai_runtime.directory.as_os_str().is_empty()
            || !settings.ai_runtime.node.as_os_str().is_empty()
            || !settings.ai_runtime.browser.as_os_str().is_empty();
        if runtime_overridden {
            self.runtime_custom_open = true;
        }
        let subtitle = t!("settings.ai_advanced_subtitle");
        ui_kit::collapsible_section(
            ui,
            "settings_ai_advanced",
            &t!("settings.ai_advanced_title"),
            Some(subtitle.as_ref()),
            false,
            |ui| {
                // 3-column limits grid.
                let gap = theme::SPACE_3;
                let cell_w = ((ui.available_width() - gap * 2.0) / 3.0).max(110.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui(egui::vec2(cell_w, 0.0), |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(t!("settings.ai_attempts_short"))
                                    .size(theme::FONT_BODY)
                                    .color(theme::TEXT_SECONDARY),
                            );
                            changed |= ui
                                .add(
                                    egui::DragValue::new(&mut settings.ai_limits.max_attempts)
                                        .range(1..=5),
                                )
                                .changed();
                        });
                    });
                    ui.allocate_ui(egui::vec2(cell_w, 0.0), |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(t!("settings.ai_timeout_short"))
                                    .size(theme::FONT_BODY)
                                    .color(theme::TEXT_SECONDARY),
                            );
                            changed |= ui
                                .add(
                                    egui::DragValue::new(
                                        &mut settings.ai_limits.provider_timeout_secs,
                                    )
                                    .range(10..=3600)
                                    .suffix(" s"),
                                )
                                .changed();
                        });
                    });
                    ui.allocate_ui(egui::vec2(cell_w, 0.0), |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(t!("settings.ai_render_timeout_short"))
                                    .size(theme::FONT_BODY)
                                    .color(theme::TEXT_SECONDARY),
                            );
                            changed |= ui
                                .add(
                                    egui::DragValue::new(
                                        &mut settings.ai_limits.render_timeout_secs,
                                    )
                                    .range(10..=3600)
                                    .suffix(" s"),
                                )
                                .changed();
                        });
                    });
                });

                ui.add_space(theme::SPACE_3);
                hairline(ui);
                ui.add_space(theme::SPACE_3);

                // Local Remotion runtime status + optional custom path overrides.
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(t!("ai_sequence.runtime"))
                            .size(theme::FONT_BODY)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    if runtime_overridden {
                        ui_kit::status_pill(
                            ui,
                            ui_kit::Tone::Accent,
                            &t!("settings.ai_runtime_custom"),
                            true,
                        );
                    } else {
                        ui_kit::status_pill(
                            ui,
                            ui_kit::Tone::Success,
                            &t!("settings.ai_runtime_auto"),
                            true,
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui_kit::ghost_button(ui, t!("settings.ai_runtime_customize")).clicked() {
                            self.runtime_custom_open = !self.runtime_custom_open;
                        }
                    });
                });
                if self.runtime_custom_open {
                    ui.add_space(theme::SPACE_2);
                    for (label, path) in [
                        (
                            t!("ai_sequence.runtime_directory"),
                            &mut settings.ai_runtime.directory,
                        ),
                        (t!("ai_sequence.node"), &mut settings.ai_runtime.node),
                        (t!("ai_sequence.browser"), &mut settings.ai_runtime.browser),
                    ] {
                        ui.label(
                            egui::RichText::new(label)
                                .size(theme::FONT_SMALL)
                                .color(theme::TEXT_SECONDARY),
                        );
                        let mut text = path.to_string_lossy().into_owned();
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut text)
                                    .desired_width(ui.available_width()),
                            )
                            .changed()
                        {
                            *path = text.into();
                            changed = true;
                        }
                    }
                }

                ui.add_space(theme::SPACE_3);
                hairline(ui);
                ui.add_space(theme::SPACE_3);

                // Whisper / Piper models directory.
                ui.horizontal(|ui| {
                    let left_w = (ui.available_width() - 210.0).max(120.0);
                    ui.allocate_ui(egui::vec2(left_w, 0.0), |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(t!("settings.models_dir"))
                                    .size(theme::FONT_BODY)
                                    .strong()
                                    .color(theme::TEXT_PRIMARY),
                            );
                            let shown = crate::subtitles::models_dir()
                                .map(|d| crate::home::abbreviate_home(&d))
                                .unwrap_or_default();
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&shown)
                                        .size(theme::FONT_SMALL)
                                        .color(theme::TEXT_SECONDARY),
                                )
                                .truncate(),
                            )
                            .on_hover_text(shown);
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                        if ui_kit::secondary_button(ui, t!("settings.models_dir_choose"), true)
                            .clicked()
                        {
                            pick_models_dir = true;
                        }
                        if settings.models_dir.is_some()
                            && ui_kit::ghost_button(ui, t!("settings.ai_models_default_short"))
                                .clicked()
                        {
                            settings.models_dir = None;
                            changed = true;
                        }
                    });
                });

                ui.add_space(theme::SPACE_3);
                hairline(ui);
                ui.add_space(theme::SPACE_3);

                // Dubbing cloud translation toggle.
                ui.horizontal(|ui| {
                    let left_w = (ui.available_width() - 48.0).max(120.0);
                    ui.allocate_ui(egui::vec2(left_w, 0.0), |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(t!("dub.cloud_consent"))
                                    .size(theme::FONT_BODY)
                                    .strong()
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(t!("dub.cloud_consent_hint"))
                                        .size(theme::FONT_SMALL)
                                        .color(theme::TEXT_SECONDARY),
                                )
                                .wrap(),
                            );
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        changed |= ui_kit::toggle_switch(
                            ui,
                            &mut settings.shorts.dub.allow_cloud_translation,
                        )
                        .changed();
                    });
                });
            },
        );

        (changed, pick_models_dir, key_changed)
    }

    fn has_gemini_key(&self) -> bool {
        !self.gemini_saved_key.is_empty()
            || std::env::var("GEMINI_API_KEY").is_ok_and(|key| !key.trim().is_empty())
    }

    fn start_gemini_model_fetch(&mut self) {
        self.ai_models_attempted = true;
        let (tx, rx) = std::sync::mpsc::channel();
        self.ai_model_request = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(crate::gemini::list_models());
        });
    }

    fn model_selector_row(&mut self, ui: &mut egui::Ui, settings: &mut Settings) -> bool {
        let mut changed = false;
        let is_gemini = settings.ai_provider == Provider::Gemini;
        let builtin_gemini = is_gemini && settings.ai_model == "gemini-4-hydrogen";
        let model_in_list = is_gemini
            && !settings.ai_model.is_empty()
            && (builtin_gemini || self.ai_models.iter().any(|m| m == &settings.ai_model));
        let show_custom = self.ai_custom_model || (!settings.ai_model.is_empty() && !model_in_list);

        let row_w = ui.available_width();
        let right_w = if is_gemini { 284.0_f32 } else { 248.0_f32 }.min(row_w * 0.6);
        let left_w = (row_w - right_w - theme::SPACE_2).max(100.0);
        let (row_rect, _) = ui.allocate_exact_size(egui::vec2(row_w, 36.0), egui::Sense::hover());
        let left_rect = row_rect.with_max_x(row_rect.left() + left_w);
        let right_rect = row_rect.with_min_x(row_rect.right() - right_w);

        let mut left_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        left_ui.spacing_mut().item_spacing.y = 2.0;
        left_ui.label(
            egui::RichText::new(t!("settings.ai_model_label"))
                .size(theme::FONT_BODY)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        left_ui.label(
            egui::RichText::new(t!("settings.ai_model_caption"))
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_DISABLED),
        );

        let mut right_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(right_rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        right_ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        if is_gemini {
            if self.ai_model_request.is_some() {
                right_ui.spinner();
            } else if ui_kit::icon_button(
                &mut right_ui,
                theme::CONTROL_HEIGHT,
                false,
                ui_kit::icons::reset,
                &t!("settings.ai_model_refresh"),
            )
            .clicked()
            {
                self.start_gemini_model_fetch();
            }
        }
        let selected_label = if show_custom && !settings.ai_model.is_empty() {
            settings.ai_model.clone()
        } else if show_custom {
            t!("settings.ai_model_custom").into_owned()
        } else if settings.ai_model.is_empty() {
            t!("settings.ai_model_auto").into_owned()
        } else {
            settings.ai_model.clone()
        };
        let combo_w = if is_gemini { right_w - 36.0 } else { right_w }.max(140.0);
        egui::ComboBox::from_id_salt("ai_unified_model")
            .width(combo_w)
            .height(theme::FIELD_HEIGHT)
            .selected_text(selected_label)
            .show_ui(&mut right_ui, |ui| {
                if ui
                    .selectable_label(
                        !show_custom && settings.ai_model.is_empty(),
                        t!("settings.ai_model_auto"),
                    )
                    .clicked()
                {
                    settings.ai_model.clear();
                    self.ai_custom_model = false;
                    changed = true;
                }
                if is_gemini {
                    ui.separator();
                    let default_model = "gemini-4-hydrogen";
                    if !self.ai_models.iter().any(|m| m == default_model)
                        && ui
                            .selectable_label(
                                !self.ai_custom_model && settings.ai_model == default_model,
                                default_model,
                            )
                            .clicked()
                    {
                        settings.ai_model = default_model.to_owned();
                        self.ai_custom_model = false;
                        changed = true;
                    }
                    for model in &self.ai_models {
                        if ui
                            .selectable_label(
                                !self.ai_custom_model && settings.ai_model == *model,
                                model,
                            )
                            .clicked()
                        {
                            settings.ai_model = model.clone();
                            self.ai_custom_model = false;
                            changed = true;
                        }
                    }
                }
                ui.separator();
                if ui
                    .selectable_label(show_custom, t!("settings.ai_model_custom"))
                    .clicked()
                {
                    self.ai_custom_model = true;
                }
            });

        if show_custom {
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut settings.ai_model)
                            .hint_text(t!("settings.ai_model_custom_hint"))
                            .desired_width(ui.available_width()),
                    )
                    .changed();
            });
        }

        if is_gemini && !settings.ai_model.is_empty() {
            ui.add_space(theme::SPACE_2);
            let (tone, pill_text) = match crate::gemini::free_tier_info(&settings.ai_model) {
                crate::gemini::FreeTierInfo::ListedFree => {
                    (ui_kit::Tone::Success, t!("settings.ai_tier_free"))
                }
                crate::gemini::FreeTierInfo::PaidOnly => {
                    (ui_kit::Tone::Warning, t!("settings.ai_tier_paid"))
                }
                crate::gemini::FreeTierInfo::Unknown => {
                    (ui_kit::Tone::Neutral, t!("settings.ai_tier_unknown"))
                }
            };
            ui_kit::status_pill(ui, tone, &pill_text, true)
                .on_hover_text(crate::gemini::free_tier_label(&settings.ai_model));
        }

        if let Some(error) = &self.ai_model_error {
            ui.add_space(theme::SPACE_1);
            ui.label(
                egui::RichText::new(error)
                    .size(theme::FONT_SMALL)
                    .color(theme::ERROR),
            );
        }
        changed
    }

    /// Returns `(key_changed, should_reprobe)`.
    fn gemini_key_row(&mut self, ui: &mut egui::Ui) -> (bool, bool) {
        let mut key_changed = false;
        let mut reprobe = false;
        let location_hint = crate::ai_clips::key_path().ok().map(|p| {
            t!(
                "settings.gemini_key_location",
                path = crate::home::abbreviate_home(&p)
            )
        });

        let saved_exists = !self.gemini_saved_key.is_empty();
        if saved_exists && !self.gemini_editing {
            let row_w = ui.available_width();
            let right_w = 290.0_f32.min(row_w * 0.58);
            let left_w = (row_w - right_w - theme::SPACE_2).max(100.0);
            let (row_rect, _) =
                ui.allocate_exact_size(egui::vec2(row_w, 36.0), egui::Sense::hover());
            let left_rect = row_rect.with_max_x(row_rect.left() + left_w);
            let right_rect = row_rect.with_min_x(row_rect.right() - right_w);
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            left_ui.spacing_mut().item_spacing.y = 2.0;
            left_ui.label(
                egui::RichText::new(t!("settings.ai_key_title"))
                    .size(theme::FONT_BODY)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            let cap = left_ui.add(
                egui::Label::new(
                    egui::RichText::new(t!("settings.ai_key_caption"))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_DISABLED),
                )
                .truncate(),
            );
            if let Some(hint) = &location_hint {
                cap.on_hover_text(hint.as_ref());
            }
            let mut right_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            right_ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            if ui_kit::ghost_button(&mut right_ui, t!("settings.ai_key_remove")).clicked() {
                match crate::ai_clips::delete_key() {
                    Ok(()) => {
                        self.gemini_saved_key.clear();
                        self.gemini_draft.clear();
                        self.gemini_editing = true;
                        self.gemini_notice = Some((
                            ui_kit::Tone::Success,
                            t!("settings.gemini_key_deleted").into_owned(),
                        ));
                        key_changed = true;
                        reprobe = true;
                    }
                    Err(error) => {
                        self.gemini_notice = Some((ui_kit::Tone::Error, error));
                    }
                }
            }
            if ui_kit::secondary_button(&mut right_ui, t!("settings.ai_key_edit"), true).clicked() {
                self.gemini_draft.clear();
                self.gemini_editing = true;
            }
            ui_kit::status_pill(
                &mut right_ui,
                ui_kit::Tone::Neutral,
                &mask_api_key(&self.gemini_saved_key),
                false,
            );
        } else {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(t!("settings.ai_key_title"))
                        .size(theme::FONT_BODY)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.hyperlink_to(
                        egui::RichText::new(t!("settings.gemini_key_get"))
                            .size(theme::FONT_SMALL)
                            .color(theme::ACCENT_TEXT),
                        "https://aistudio.google.com/apikey",
                    );
                });
            });
            ui.label(
                egui::RichText::new(t!("settings.ai_key_caption"))
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_DISABLED),
            );
            ui.add_space(theme::SPACE_2);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                let buttons_w = if saved_exists { 190.0 } else { 112.0 };
                let input_w = (ui.available_width() - buttons_w).max(120.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.gemini_draft)
                        .password(true)
                        .desired_width(input_w)
                        .hint_text(t!("settings.gemini_key_placeholder")),
                );
                if ui_kit::primary_button(
                    ui,
                    t!("settings.gemini_key_save"),
                    !self.gemini_draft.trim().is_empty(),
                )
                .clicked()
                {
                    let trimmed = self.gemini_draft.trim().to_owned();
                    match crate::ai_clips::save_key(&trimmed) {
                        Ok(()) => {
                            self.gemini_saved_key = trimmed;
                            self.gemini_draft.clear();
                            self.gemini_editing = false;
                            self.gemini_notice = Some((
                                ui_kit::Tone::Success,
                                t!("settings.gemini_key_saved").into_owned(),
                            ));
                            key_changed = true;
                            reprobe = true;
                        }
                        Err(error) => {
                            self.gemini_notice = Some((ui_kit::Tone::Error, error));
                        }
                    }
                }
                if saved_exists && ui_kit::ghost_button(ui, t!("common.cancel")).clicked() {
                    self.gemini_draft.clear();
                    self.gemini_editing = false;
                }
            });
        }
        if let Some((tone, notice)) = &self.gemini_notice {
            ui.add_space(theme::SPACE_2);
            let color = match tone {
                ui_kit::Tone::Success => theme::SUCCESS,
                ui_kit::Tone::Error => theme::ERROR,
                _ => theme::TEXT_SECONDARY,
            };
            ui.label(
                egui::RichText::new(notice)
                    .size(theme::FONT_SMALL)
                    .color(color),
            );
        }
        (key_changed, reprobe)
    }

    fn capture_key(&mut self, ctx: &egui::Context, keymap: &mut Keymap) -> bool {
        let Some(capture) = self.capture else {
            return false;
        };
        let pressed = ctx.input(|i| i.events.iter().find_map(Shortcut::captured));
        let Some(shortcut) = pressed else {
            return false;
        };
        self.capture = None;
        if shortcut == Shortcut::plain(egui::Key::Escape) {
            return false;
        }
        let stolen = keymap.assign(capture.action, capture.slot, shortcut);
        self.notice = (!stolen.is_empty()).then(|| {
            let names: Vec<Cow<str>> = stolen.iter().map(|a| a.label()).collect();
            t!(
                "settings.shortcut_taken_from",
                shortcut = shortcut,
                actions = names.join(", ")
            )
            .into_owned()
        });
        true
    }

    fn shortcuts_section(&mut self, ui: &mut egui::Ui, keymap: &mut Keymap) -> bool {
        let mut changed = false;
        section_page_header(
            ui,
            &t!("settings.section_shortcuts"),
            Some(&t!("settings.shortcuts_hint")),
        );
        if let Some(notice) = &self.notice {
            ui.add_space(theme::SPACE_2);
            amber_banner(ui, |ui| {
                ui.label(
                    egui::RichText::new(notice)
                        .size(theme::FONT_BODY)
                        .color(theme::WARNING),
                );
            });
        }
        ui.add_space(theme::SPACE_3);
        let mut category = Cow::Borrowed("");
        for action in Action::ALL {
            if action.category() != category {
                if !category.is_empty() {
                    ui.add_space(theme::SPACE_3);
                }
                category = action.category();
                ui.label(
                    egui::RichText::new(category.as_ref())
                        .size(theme::FONT_SECTION)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(theme::SPACE_1);
            }
            ui_kit::inset_card(ui, theme::SPACE_2, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [240.0, 22.0],
                        egui::Label::new(
                            egui::RichText::new(action.label())
                                .size(theme::FONT_BODY)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        changed |= self.bindings_row(ui, keymap, action);
                    });
                });
            });
            ui.add_space(theme::SPACE_1);
        }
        ui.add_space(theme::SPACE_4);
        if ui_kit::secondary_button(ui, t!("settings.restore_defaults"), true).clicked() {
            *keymap = Keymap::default();
            self.capture = None;
            self.notice = None;
            changed = true;
        }
        changed
    }

    fn bindings_row(&mut self, ui: &mut egui::Ui, keymap: &mut Keymap, action: Action) -> bool {
        let capture = self.capture;
        let waiting = |slot| capture.is_some_and(|c| c.action == action && c.slot == slot);
        let mut remove = None;
        let add_label = if waiting(None) {
            t!("settings.press_a_key")
        } else {
            "+".into()
        };
        if ui_kit::ghost_button(ui, add_label)
            .on_hover_text(t!("settings.add_shortcut"))
            .clicked()
        {
            self.capture = Some(Capture { action, slot: None });
        }
        for (slot, shortcut) in keymap.shortcuts(action).iter().enumerate().rev() {
            if ui_kit::icon_button(
                ui,
                theme::CONTROL_HEIGHT,
                false,
                ui_kit::icons::x,
                &t!("settings.remove"),
            )
            .clicked()
            {
                remove = Some(slot);
            }
            let text = if waiting(Some(slot)) {
                t!("settings.press_a_key").into_owned()
            } else {
                shortcut.to_string()
            };
            if ui_kit::secondary_button(ui, text, true).clicked() {
                self.capture = Some(Capture {
                    action,
                    slot: Some(slot),
                });
            }
        }
        if let Some(slot) = remove {
            keymap.remove(action, slot);
            self.capture = None;
            return true;
        }
        false
    }
}

fn ordered_providers() -> Vec<Provider> {
    let preferred = [
        Provider::Antigravity,
        Provider::Claude,
        Provider::Gemini,
        Provider::Codex,
    ];
    let mut list: Vec<Provider> = preferred
        .into_iter()
        .filter(|p| Provider::ALL.contains(p))
        .collect();
    for &provider in &Provider::ALL {
        if !list.contains(&provider) {
            list.push(provider);
        }
    }
    list
}

fn provider_description(provider: Provider) -> Cow<'static, str> {
    match provider {
        Provider::Antigravity => t!("settings.ai_desc_antigravity"),
        Provider::Gemini => t!("settings.ai_desc_gemini"),
        Provider::Claude | Provider::Codex | Provider::OpenCode => t!("settings.ai_desc_cli"),
    }
}

fn provider_health_pill(ui: &mut egui::Ui, health: Option<&ProviderHealth>) {
    match health {
        None => {
            ui_kit::status_pill(
                ui,
                ui_kit::Tone::Neutral,
                &t!("settings.ai_checking"),
                false,
            );
        }
        Some(ProviderHealth::Ready { version }) => {
            let resp = ui_kit::status_pill(
                ui,
                ui_kit::Tone::Success,
                &t!("settings.ai_status_ready"),
                true,
            );
            if let Some(ver) = version {
                resp.on_hover_text(ver);
            }
        }
        Some(ProviderHealth::KeyConfigured) => {
            ui_kit::status_pill(
                ui,
                ui_kit::Tone::Success,
                &t!("settings.ai_status_key_saved"),
                true,
            );
        }
        Some(ProviderHealth::KeyMissing) => {
            ui_kit::status_pill(
                ui,
                ui_kit::Tone::Warning,
                &t!("settings.ai_status_key_missing"),
                true,
            );
        }
        Some(ProviderHealth::Unavailable { reason }) => {
            let resp = ui_kit::status_pill(
                ui,
                ui_kit::Tone::Error,
                &t!("settings.ai_status_unavailable"),
                true,
            );
            if !reason.is_empty() {
                resp.on_hover_text(reason);
            }
        }
    }
}

pub(crate) fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••".to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}••••{tail}")
}

fn sidebar_nav_item(ui: &mut egui::Ui, active: bool, section: Section) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 34.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if active {
        theme::ACCENT_SOFT
    } else if response.hovered() {
        theme::BG_RAISED_HOVER
    } else {
        egui::Color32::TRANSPARENT
    };
    let fg = if active {
        theme::ACCENT_TEXT
    } else if response.hovered() {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    };
    ui.painter().rect_filled(rect, theme::RADIUS_CONTROL, fill);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::Vec2::splat(15.0),
    );
    (section.icon())(ui.painter(), icon_rect, fg);
    ui.painter().text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        section.title(),
        egui::FontId::proportional(theme::FONT_BODY),
        fg,
    );
    response
}

fn section_page_header(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .size(20.0)
            .strong()
            .color(theme::TEXT_PRIMARY),
    );
    if let Some(sub) = subtitle {
        ui.add_space(theme::SPACE_1);
        ui.label(
            egui::RichText::new(sub)
                .size(theme::FONT_BODY)
                .color(theme::TEXT_SECONDARY),
        );
    }
}

fn hairline(ui: &mut egui::Ui) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
    );
}

fn amber_banner(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::WARNING_SOFT)
        .stroke(egui::Stroke::new(1.0, theme::WARNING))
        .corner_radius(theme::control_radius())
        .inner_margin(egui::Margin::same(theme::SPACE_3 as i8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
}

fn toggle_row(ui: &mut egui::Ui, label: &str, hint: Option<&str>, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let text_resp = ui.label(
                egui::RichText::new(label)
                    .size(theme::FONT_BODY)
                    .color(theme::TEXT_PRIMARY),
            );
            if let Some(h) = hint {
                text_resp.on_hover_text(h);
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed = ui_kit::toggle_switch(ui, value).changed();
        });
    });
    changed
}

fn general_section(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    let mut changed = false;
    section_page_header(ui, &t!("settings.section_general"), None);
    ui.add_space(theme::SPACE_4);

    ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(t!("settings.language"))
                    .size(theme::FONT_BODY)
                    .color(theme::TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let items: Vec<_> = Language::ALL
                    .iter()
                    .map(|language| (*language, language.label().to_string(), true))
                    .collect();
                let lang_changed = preview_combo(
                    ui,
                    "settings_language",
                    &mut settings.language,
                    &items,
                    None,
                    None,
                    None,
                );
                if lang_changed {
                    settings.language.apply();
                    changed = true;
                }
            });
        });

        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);

        changed |= toggle_row(
            ui,
            &t!("settings.kinetic_scroll"),
            None,
            &mut settings.kinetic_scroll,
        );
        ui.add_space(theme::SPACE_2);
        changed |= toggle_row(
            ui,
            &t!("settings.kinetic_scroll_media_pool"),
            None,
            &mut settings.kinetic_scroll_media_pool,
        );
        ui.add_space(theme::SPACE_2);
        changed |= toggle_row(
            ui,
            &t!("update.check_at_startup"),
            None,
            &mut settings.check_updates,
        );
    });
    changed
}

pub(crate) fn input_device_picker(
    ui: &mut egui::Ui,
    input_device: &mut Option<String>,
    input_devices: &[String],
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(t!("settings.input_device"));
        let default = t!("settings.input_device_default").into_owned();
        let missing = input_device
            .clone()
            .filter(|name| !input_devices.contains(name));
        egui::ComboBox::from_id_salt("input_device")
            .width(200.0)
            .selected_text(input_device.as_deref().unwrap_or(&default))
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(input_device, None, &default).changed();
                // A device unplugged since keeps its place: the recording
                // falls back to the default until it is back.
                for name in input_devices.iter().chain(missing.as_ref()) {
                    changed |= ui
                        .selectable_value(input_device, Some(name.clone()), name)
                        .changed();
                }
            });
    });
    changed
}

/// `(changed, pick the folder)`.
fn recording_section(
    ui: &mut egui::Ui,
    settings: &mut Settings,
    input_devices: &[String],
    formats: &[AudioFileFormat],
) -> (bool, bool) {
    let mut changed = false;
    let mut pick = false;
    section_page_header(ui, &t!("settings.section_recording"), None);
    ui.add_space(theme::SPACE_4);

    ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
        changed |= input_device_picker(ui, &mut settings.input_device, input_devices);

        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);

        ui.horizontal(|ui| {
            ui.label(t!("settings.recording_format"));
            let current = AudioFileFormat::resolve(settings.recording_format);
            egui::ComboBox::from_id_salt("settings_recording_format")
                .width(180.0)
                .selected_text(current.label())
                .show_ui(ui, |ui| {
                    for &format in formats {
                        if ui
                            .selectable_label(format == current, format.label())
                            .clicked()
                        {
                            settings.recording_format = Some(format);
                            changed = true;
                        }
                    }
                });
        });
        if settings
            .recording_format
            .is_some_and(|f| !formats.contains(&f))
        {
            ui.add_space(theme::SPACE_1);
            ui.label(
                egui::RichText::new(t!("settings.recording_format_missing"))
                    .size(theme::FONT_SMALL)
                    .color(theme::WARNING),
            );
        }

        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);

        ui.label(
            egui::RichText::new(t!("settings.recording_dir"))
                .size(theme::FONT_BODY)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.add_space(theme::SPACE_2);
        if ui
            .radio(
                settings.recording_dir.is_none(),
                t!("settings.recording_dir_project"),
            )
            .clicked()
            && settings.recording_dir.is_some()
        {
            settings.recording_dir = None;
            changed = true;
        }
        ui.horizontal(|ui| {
            // Choosing "another folder" is choosing which one.
            pick |= ui
                .radio(
                    settings.recording_dir.is_some(),
                    t!("settings.recording_dir_other"),
                )
                .clicked();
            if let Some(dir) = &settings.recording_dir {
                ui.label(
                    egui::RichText::new(crate::home::abbreviate_home(dir))
                        .size(theme::FONT_SMALL)
                        .color(theme::TEXT_SECONDARY),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui_kit::secondary_button(ui, t!("settings.recording_dir_choose"), true).clicked()
                {
                    pick = true;
                }
            });
        });
    });

    (changed, pick)
}

fn integrations_section(ui: &mut egui::Ui, settings: &mut Settings, forced: bool) -> bool {
    let mut changed = false;
    section_page_header(
        ui,
        &t!("settings.section_integrations"),
        Some(&t!("settings.mcp_copy_hint")),
    );
    ui.add_space(theme::SPACE_4);

    ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
        changed |= toggle_row(
            ui,
            &t!("settings.mcp_enabled"),
            Some(&t!("settings.mcp_enabled_hint")),
            &mut settings.mcp_enabled,
        );
        if forced && !settings.mcp_enabled {
            ui.add_space(theme::SPACE_2);
            ui_kit::status_pill(ui, ui_kit::Tone::Accent, &t!("settings.mcp_forced"), true);
        }
        ui.add_space(theme::SPACE_2);
        ui.label(
            egui::RichText::new(t!("settings.mcp_enabled_hint"))
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_SECONDARY),
        );
        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);

        ui.label(
            egui::RichText::new(t!("settings.mcp_command_label"))
                .size(theme::FONT_BODY)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.add_space(theme::SPACE_1);
        // Inside an AppImage, `current_exe` is the temporary mount.
        let exe = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok())
            .map(|exe| {
                // Linux marks a binary replaced while running.
                let path = exe.display().to_string();
                PathBuf::from(path.strip_suffix(" (deleted)").unwrap_or(&path))
            });
        let command = format!(
            "{} mcp --attach",
            exe.map_or_else(|| "vv-app".into(), |exe| exe.display().to_string())
        );
        ui.add(
            egui::TextEdit::singleline(&mut command.as_str())
                .code_editor()
                .desired_width(f32::INFINITY),
        );
    });
    changed
}

/// Under `Auto` if it is what failed, else under `Off`, where the app
/// moved the setting.
fn warns_under(
    fallback: &crate::hw_decode::Fallback,
    mode: crate::hw_decode::HwDecodeMode,
) -> bool {
    use crate::hw_decode::HwDecodeMode;
    match fallback.mode {
        HwDecodeMode::Auto => mode == HwDecodeMode::Auto,
        _ => mode == HwDecodeMode::Off,
    }
}

fn hw_decode_settings(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    use crate::hw_decode::HwDecodeMode;
    let mut changed = false;
    ui.label(
        egui::RichText::new(t!("settings.hw_decode"))
            .size(theme::FONT_SECTION)
            .strong()
            .color(theme::TEXT_PRIMARY),
    );
    ui.add_space(theme::SPACE_2);
    ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
        for &mode in HwDecodeMode::available() {
            let (label, hint) = match mode {
                HwDecodeMode::Auto => {
                    let label = match crate::hw_decode::auto_device() {
                        None => t!("settings.hw_decode_auto").into_owned(),
                        Some(device) => format!(
                            "{} ({})",
                            t!("settings.hw_decode_auto"),
                            device.map_or_else(
                                || t!("settings.hw_decode_auto_cpu").into_owned(),
                                |d| crate::hw_decode::device_label(&d)
                            )
                        ),
                    };
                    (label.into(), Some(t!("settings.hw_decode_auto_hint")))
                }
                HwDecodeMode::Off => (t!("settings.hw_decode_off"), None),
                HwDecodeMode::Nvdec => (t!("settings.hw_decode_nvdec"), None),
                HwDecodeMode::Vaapi => (
                    t!("settings.hw_decode_vaapi"),
                    Some(t!("settings.hw_decode_vaapi_hint")),
                ),
                HwDecodeMode::Vulkan => (
                    t!("settings.hw_decode_vulkan"),
                    Some(t!("settings.hw_decode_vulkan_hint")),
                ),
            };
            let response = ui.radio_value(&mut settings.hw_decode, mode, label);
            let response = match hint {
                Some(hint) => response.on_hover_text(hint),
                None => response,
            };
            changed |= response.changed();
            if let Some(fallback) = crate::hw_decode::fallback()
                && warns_under(&fallback, mode)
            {
                let devices: Vec<String> = fallback
                    .devices
                    .iter()
                    .map(crate::hw_decode::device_label)
                    .collect();
                ui.add_space(theme::SPACE_1);
                amber_banner(ui, |ui| {
                    ui.label(
                        egui::RichText::new(t!(
                            "settings.hw_decode_failed",
                            devices = devices.join(", ")
                        ))
                        .size(theme::FONT_SMALL)
                        .color(theme::WARNING),
                    );
                });
            }
        }
        if crate::hw_decode::has_intel_gpu() == Some(true) {
            ui.add_space(theme::SPACE_2);
            changed |= toggle_row(
                ui,
                &t!("settings.hw_decode_intel_experimental"),
                Some(&t!("settings.hw_decode_intel_experimental_hint")),
                &mut settings.intel_experimental_decode,
            );
        }
        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);
        ui.add_enabled_ui(settings.hw_decode != HwDecodeMode::Off, |ui| {
            ui.horizontal(|ui| {
                ui.label(t!("settings.hw_decode_memory"))
                    .on_hover_text(t!("settings.hw_decode_memory_hint"));
                let mut budget_mb = (settings.hw_decode_budget_bytes() / 1_000_000) as u32;
                if ui
                    .add(
                        egui::DragValue::new(&mut budget_mb)
                            .range(100..=64000)
                            .suffix(" MB"),
                    )
                    .on_hover_text(t!("settings.hw_decode_memory_hint"))
                    .changed()
                {
                    settings.hw_decode_budget_bytes = Some(budget_mb as usize * 1_000_000);
                    changed = true;
                }
                if settings.hw_decode_budget_bytes.is_some()
                    && ui_kit::ghost_button(ui, t!("settings.hw_decode_memory_reset")).clicked()
                {
                    settings.hw_decode_budget_bytes = None;
                    changed = true;
                }
            });
        });
    });
    changed
}

fn playback_section(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    let mut changed = false;
    section_page_header(ui, &t!("settings.section_playback"), None);
    ui.add_space(theme::SPACE_4);

    ui.label(
        egui::RichText::new(t!("settings.read_ahead"))
            .size(theme::FONT_SECTION)
            .strong()
            .color(theme::TEXT_PRIMARY),
    );
    ui.add_space(theme::SPACE_2);
    ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
        egui::Grid::new("settings_read_ahead")
            .num_columns(2)
            .spacing([theme::SPACE_4, theme::SPACE_2])
            .show(ui, |ui| {
                ui.label(t!("settings.read_ahead_forward"))
                    .on_hover_text(t!("settings.read_ahead_forward_hint"));
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut settings.lookahead_secs)
                            .range(0.0..=30.0)
                            .speed(0.1)
                            .suffix(" s"),
                    )
                    .on_hover_text(t!("settings.read_ahead_forward_hint"))
                    .changed();
                ui.end_row();

                ui.label(t!("settings.read_ahead_behind"))
                    .on_hover_text(t!("settings.read_ahead_behind_hint"));
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut settings.behind_secs)
                            .range(0.0..=30.0)
                            .speed(0.1)
                            .suffix(" s"),
                    )
                    .on_hover_text(t!("settings.read_ahead_behind_hint"))
                    .changed();
                ui.end_row();

                ui.label(t!("settings.video_cache"))
                    .on_hover_text(t!("settings.video_cache_hint"));
                let mut budget_mb = (settings.cache_budget_bytes / 1_000_000) as u32;
                if ui
                    .add(
                        egui::DragValue::new(&mut budget_mb)
                            .range(100..=8000)
                            .suffix(" MB"),
                    )
                    .on_hover_text(t!("settings.video_cache_hint"))
                    .changed()
                {
                    settings.cache_budget_bytes = budget_mb as usize * 1_000_000;
                    changed = true;
                }
                ui.end_row();

                ui.label(t!("settings.audio_cache"))
                    .on_hover_text(t!("settings.audio_cache_hint"));
                let mut budget_mb = (settings.audio_budget_bytes / 1_000_000) as u32;
                if ui
                    .add(
                        egui::DragValue::new(&mut budget_mb)
                            .range(crate::settings::AUDIO_BUDGET_MB)
                            .suffix(" MB"),
                    )
                    .on_hover_text(t!("settings.audio_cache_hint"))
                    .changed()
                {
                    settings.audio_budget_bytes = budget_mb as usize * 1_000_000;
                    changed = true;
                }
                ui.end_row();
            });
        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);
        changed |= toggle_row(
            ui,
            &t!("settings.fast_playback_shown_frames_only"),
            Some(&t!("settings.fast_playback_shown_frames_only_hint")),
            &mut settings.fast_playback_shown_frames_only,
        );
        ui.add_space(theme::SPACE_2);
        changed |= toggle_row(
            ui,
            &t!("settings.keyframes_when_behind"),
            Some(&t!("settings.keyframes_when_behind_hint")),
            &mut settings.keyframes_when_behind,
        );
    });

    ui.add_space(theme::SPACE_4);
    changed |= hw_decode_settings(ui, settings);

    ui.add_space(theme::SPACE_4);
    ui.label(
        egui::RichText::new(t!("settings.proxy"))
            .size(theme::FONT_SECTION)
            .strong()
            .color(theme::TEXT_PRIMARY),
    );
    ui.add_space(theme::SPACE_2);
    ui_kit::inset_card(ui, theme::SPACE_4, |ui| {
        changed |= toggle_row(
            ui,
            &t!("menu.use_proxy"),
            Some(&t!("menu.use_proxy_hint")),
            &mut settings.proxy_enabled,
        );
        ui.add_space(theme::SPACE_2);
        ui.add_enabled_ui(!settings.proxy_enabled, |ui| {
            changed |= toggle_row(
                ui,
                &t!("settings.proxy_auto"),
                Some(&t!("settings.proxy_auto_hint")),
                &mut settings.proxy_auto,
            );
        });
        ui.add_space(theme::SPACE_3);
        hairline(ui);
        ui.add_space(theme::SPACE_3);
        ui.add_enabled_ui(settings.proxy().is_some(), |ui| {
            ui.horizontal(|ui| {
                ui.label(t!("settings.proxy_quality"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let low = t!("settings.proxy_quality_low");
                    let med = t!("settings.proxy_quality_medium");
                    let high = t!("settings.proxy_quality_high");
                    let items = [
                        (ProxyQuality::Low, low.as_ref()),
                        (ProxyQuality::Medium, med.as_ref()),
                        (ProxyQuality::High, high.as_ref()),
                    ];
                    ui.allocate_ui(egui::vec2(236.0, theme::CONTROL_HEIGHT), |ui| {
                        changed |= ui_kit::segmented_control(
                            ui,
                            "settings_proxy_quality",
                            &items,
                            &mut settings.proxy_quality,
                        );
                    });
                });
            });
            ui.add_space(theme::SPACE_1);
            ui.label(
                egui::RichText::new(t!("settings.proxy_quality_note"))
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_SECONDARY),
            );
        });
    });
    changed
}

pub(crate) fn sequence_api_section(ui: &mut egui::Ui, settings: &mut Settings) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(t!("settings.ai_billing_title"))
                .size(theme::FONT_BODY)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let free_label = t!("settings.ai_billing_free");
            let paid_label = t!("settings.ai_billing_paid");
            let items = [(true, free_label.as_ref()), (false, paid_label.as_ref())];
            ui.allocate_ui(egui::vec2(300.0, theme::CONTROL_HEIGHT), |ui| {
                changed |= ui_kit::segmented_control(
                    ui,
                    "settings_ai_billing_policy",
                    &items,
                    &mut settings.ai_free_only,
                );
            });
        });
    });

    ui.add_space(theme::SPACE_2);
    if settings.ai_free_only {
        let identity = crate::gemini::configured_key()
            .ok()
            .map(|key| crate::gemini::key_identity(&key));
        let mut confirmed = identity.is_some() && identity == settings.ai_free_key_identity;
        if identity.is_none() {
            ui.label(
                egui::RichText::new(t!("settings.ai_billing_missing_key"))
                    .size(theme::FONT_SMALL)
                    .color(theme::TEXT_DISABLED),
            );
        } else if !confirmed {
            amber_banner(ui, |ui| {
                ui.label(
                    egui::RichText::new(t!("settings.ai_billing_free_banner"))
                        .size(theme::FONT_SMALL)
                        .color(theme::WARNING),
                );
                ui.add_space(theme::SPACE_2);
                if ui
                    .checkbox(&mut confirmed, t!("settings.ai_billing_free_confirm"))
                    .on_hover_text(t!("ai_sequence.billing_limit"))
                    .changed()
                {
                    settings.ai_free_key_identity = if confirmed { identity } else { None };
                    changed = true;
                }
            });
        } else if ui
            .checkbox(&mut confirmed, t!("settings.ai_billing_free_confirm"))
            .on_hover_text(t!("ai_sequence.billing_limit"))
            .changed()
        {
            settings.ai_free_key_identity = if confirmed { identity } else { None };
            changed = true;
        }
    } else {
        amber_banner(ui, |ui| {
            changed |= ui
                .checkbox(
                    &mut settings.ai_allow_api,
                    t!("settings.ai_billing_paid_confirm"),
                )
                .on_hover_text(t!("ai_sequence.allow_billing"))
                .changed();
        });
    }

    ui.add_space(theme::SPACE_2);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = theme::SPACE_2;
        ui.hyperlink_to(
            egui::RichText::new(t!("settings.ai_links_quotas"))
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_SECONDARY),
            "https://aistudio.google.com/rate-limit",
        );
        ui.label(
            egui::RichText::new("·")
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_DISABLED),
        );
        ui.hyperlink_to(
            egui::RichText::new(t!("settings.ai_links_pricing"))
                .size(theme::FONT_SMALL)
                .color(theme::TEXT_SECONDARY),
            "https://aistudio.google.com/docs/pricing",
        );
    });
    changed
}

#[cfg(test)]
#[path = "tests/settings_dialog.rs"]
mod tests;
