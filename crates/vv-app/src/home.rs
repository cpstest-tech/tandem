//! The projects Home: a card per project folder, with search, sort and a
//! format filter; and the steps that open, create and leave a project.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use super::*;
use crate::projects::{self, Aspect, ProjectFsError, ProjectSummary};

const CARD_MIN_WIDTH: f32 = 260.0;
const CARD_GAP: f32 = theme::SPACE_4;
const CARD_META_HEIGHT: f32 = 66.0;
const HOME_MAX_WIDTH: f32 = 1200.0;
const HOME_HEADER_HEIGHT: f32 = 56.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum HomeSort {
    #[default]
    Recent,
    Name,
    Size,
}

impl HomeSort {
    const ALL: [HomeSort; 3] = [HomeSort::Recent, HomeSort::Name, HomeSort::Size];

    fn label(self) -> Cow<'static, str> {
        match self {
            HomeSort::Recent => t!("home.sort_recent"),
            HomeSort::Name => t!("home.sort_name"),
            HomeSort::Size => t!("home.sort_size"),
        }
    }
}

fn aspect_label(aspect: Option<Aspect>) -> Cow<'static, str> {
    match aspect {
        None => t!("home.format_all"),
        Some(Aspect::Wide) => "16:9".into(),
        Some(Aspect::Vertical) => "9:16".into(),
        Some(Aspect::Square) => "1:1".into(),
        Some(Aspect::Classic) => "4:3".into(),
        Some(Aspect::Other) => t!("home.format_other"),
        Some(Aspect::Undefined) => t!("home.format_undefined"),
    }
}

pub(crate) struct HomeCard {
    pub(crate) summary: ProjectSummary,
    cover: Option<egui::TextureHandle>,
}

struct RenameDialog {
    file: PathBuf,
    name: String,
    error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum HomeAction {
    NewProject,
    ImportProject,
    ChooseFolder,
    OpenSettings,
    Open(PathBuf),
    Rename(PathBuf),
    Duplicate(PathBuf),
    Delete(PathBuf),
    Reveal(PathBuf),
}

#[derive(Default)]
pub(crate) struct HomeState {
    /// The folder the cards come from; `None` until read, or to read again.
    scanned: Option<PathBuf>,
    cards: Vec<HomeCard>,
    scan: Option<mpsc::Receiver<ProjectSummary>>,
    search: String,
    sort: HomeSort,
    aspect: Option<Aspect>,
    rename: Option<RenameDialog>,
    confirm_delete: Option<PathBuf>,
    error: Option<String>,
}

impl HomeState {
    pub(crate) fn invalidate(&mut self) {
        self.scanned = None;
    }

    fn rescan(&mut self, root: PathBuf) {
        let (tx, rx) = mpsc::channel();
        let dir = root.clone();
        std::thread::spawn(move || {
            let files = std::sync::Mutex::new(projects::list_projects(&dir));
            let workers = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
            std::thread::scope(|scope| {
                for _ in 0..workers {
                    let tx = tx.clone();
                    let files = &files;
                    scope.spawn(move || {
                        while let Some(file) = files.lock().ok().and_then(|mut f| f.pop()) {
                            if tx.send(projects::summarize(&file)).is_err() {
                                return;
                            }
                        }
                    });
                }
            });
        });
        self.cards.clear();
        self.scan = Some(rx);
        self.scanned = Some(root);
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.scan else {
            return;
        };
        let mut received = Vec::new();
        let finished = loop {
            match rx.try_recv() {
                Ok(summary) => received.push(summary),
                Err(mpsc::TryRecvError::Empty) => break false,
                Err(mpsc::TryRecvError::Disconnected) => break true,
            }
        };
        if finished {
            self.scan = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        for summary in received {
            let cover = summary.cover.as_ref().map(|cover| {
                ctx.load_texture(
                    format!("project-cover-{}", summary.file.display()),
                    egui::ColorImage::from_rgba_unmultiplied(
                        [cover.width as usize, cover.height as usize],
                        &cover.rgba,
                    ),
                    egui::TextureOptions::LINEAR,
                )
            });
            self.cards.push(HomeCard { summary, cover });
        }
    }
}

/// Indices of the cards to show, in order.
fn visible(cards: &[HomeCard], search: &str, sort: HomeSort, aspect: Option<Aspect>) -> Vec<usize> {
    let needle = search.trim().to_lowercase();
    let mut shown: Vec<usize> = cards
        .iter()
        .enumerate()
        .filter(|(_, card)| needle.is_empty() || card.summary.name.to_lowercase().contains(&needle))
        .filter(|(_, card)| aspect.is_none_or(|a| card.summary.aspect == a))
        .map(|(index, _)| index)
        .collect();
    let summary = |index: usize| &cards[index].summary;
    match sort {
        HomeSort::Recent => shown.sort_by_key(|&index| std::cmp::Reverse(summary(index).modified)),
        HomeSort::Name => shown.sort_by_key(|&index| summary(index).name.to_lowercase()),
        HomeSort::Size => shown.sort_by_key(|&index| std::cmp::Reverse(summary(index).size_bytes)),
    }
    shown
}

pub(crate) fn fs_error_message(error: &ProjectFsError) -> String {
    match error {
        ProjectFsError::InvalidName => t!("home.invalid_name").into_owned(),
        ProjectFsError::AlreadyExists => t!("home.name_taken").into_owned(),
        ProjectFsError::NotAProjectFolder => t!("home.not_a_project_folder").into_owned(),
        ProjectFsError::Io(e) => t!("home.fs_error", error = e).into_owned(),
        ProjectFsError::Persistence(e) => t!("home.fs_error", error = e).into_owned(),
    }
}

impl VenturiApp {
    pub(crate) fn home_ui(&mut self, ui: &mut egui::Ui) {
        // An agent may have opened a project meanwhile.
        if self.session.path().is_some() {
            self.screen = Screen::Editor;
            ui.ctx().request_repaint();
            return;
        }
        let ctx = ui.ctx().clone();
        self.sync_window_title(&ctx);
        self.import_dropped_projects(&ctx);
        let root = self.settings.projects_dir();
        if self.home.scanned != root
            && let Some(root) = root.clone()
        {
            self.home.rescan(root);
        }
        self.home.poll(&ctx);

        let mut action = None;
        egui::Panel::top("home_bar")
            .exact_size(HOME_HEADER_HEIGHT)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_WINDOW)
                    .inner_margin(egui::Margin::symmetric(theme::SPACE_4 as i8, 0))
                    .stroke(egui::Stroke::NONE),
            )
            .show(ui, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
                );
                self.home_bar(ui, &mut action);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG_WINDOW))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        let pad_x = if avail_w > 900.0 {
                            theme::SPACE_6
                        } else {
                            theme::SPACE_4
                        };
                        let content_w = (avail_w - pad_x * 2.0).clamp(260.0, HOME_MAX_WIDTH);
                        let side = ((avail_w - content_w) * 0.5).max(pad_x);
                        ui.add_space(theme::SPACE_5);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(side);
                            ui.vertical(|ui| {
                                ui.set_width(content_w);
                                self.home_hero(ui, root.as_deref(), &mut action);
                                ui.add_space(theme::SPACE_5);
                                self.home_grid(ui, &mut action);
                            });
                        });
                        ui.add_space(theme::SPACE_5);
                    });
            });
        self.show_rename_dialog(&ctx);
        self.show_delete_dialog(&ctx);
        if let Some(action) = action {
            self.run_home_action(action);
        }
    }

    fn home_bar(&mut self, ui: &mut egui::Ui, action: &mut Option<HomeAction>) {
        let narrow = ui.available_width() < 760.0;
        let logo = self.about_icon(ui.ctx());
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_2;
            let (mark_rect, _) =
                ui.allocate_exact_size(egui::Vec2::splat(28.0), egui::Sense::hover());
            if let Some(texture) = &logo {
                egui::Image::new(egui::load::SizedTexture::from_handle(texture))
                    .corner_radius(theme::RADIUS_CONTROL)
                    .paint_at(ui, mark_rect);
            } else {
                ui.painter()
                    .rect_filled(mark_rect, theme::RADIUS_CONTROL, theme::ACCENT);
                ui.painter().text(
                    mark_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "T",
                    egui::FontId::proportional(15.0),
                    theme::ON_ACCENT,
                );
            }
            ui.label(
                egui::RichText::new("Tandem")
                    .size(theme::FONT_MODAL_TITLE)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                if crate::ui_kit::icon_button(
                    ui,
                    36.0,
                    false,
                    crate::ui_kit::icons::gear,
                    &t!("settings.title"),
                )
                .clicked()
                {
                    *action = Some(HomeAction::OpenSettings);
                }

                let aspect = &mut self.home.aspect;
                egui::ComboBox::from_id_salt("home_format")
                    .height(theme::FIELD_HEIGHT)
                    .selected_text(aspect_label(*aspect))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(aspect, None, aspect_label(None));
                        for option in Aspect::ALL {
                            ui.selectable_value(aspect, Some(option), aspect_label(Some(option)));
                        }
                    });

                let sort = &mut self.home.sort;
                egui::ComboBox::from_id_salt("home_sort")
                    .height(theme::FIELD_HEIGHT)
                    .selected_text(sort.label())
                    .show_ui(ui, |ui| {
                        for option in HomeSort::ALL {
                            ui.selectable_value(sort, option, option.label());
                        }
                    });

                if !narrow {
                    let search_w = (ui.available_width() - theme::SPACE_4).clamp(180.0, 260.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(search_w, theme::FIELD_HEIGHT),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            crate::ui_kit::search_field(
                                ui,
                                &mut self.home.search,
                                "home_search",
                                &t!("home.search_hint"),
                                None,
                            );
                        },
                    );
                }
            });
        });
    }

    fn home_hero(
        &mut self,
        ui: &mut egui::Ui,
        root: Option<&Path>,
        action: &mut Option<HomeAction>,
    ) {
        let count = self.home.cards.len();
        let folder = root.map_or_else(
            || t!("home.no_folder").into_owned(),
            abbreviate_home,
        );
        let summary = if count == 1 {
            t!("home.count_one", folder = folder)
        } else {
            t!("home.count_many", count = count, folder = folder)
        };
        let stacked = ui.available_width() < 640.0;
        let render_buttons = |ui: &mut egui::Ui, action: &mut Option<HomeAction>| {
            if crate::ui_kit::primary_icon_button(
                ui,
                crate::ui_kit::icons::plus,
                t!("home.new_project").into_owned(),
                true,
                40.0,
            )
            .clicked()
            {
                *action = Some(HomeAction::NewProject);
            }
            if home_secondary_cta(ui, &t!("home.import_project"), 40.0)
                .on_hover_text(t!("home.import_project_hint"))
                .clicked()
            {
                *action = Some(HomeAction::ImportProject);
            }
        };
        let render_title = |ui: &mut egui::Ui, action: &mut Option<HomeAction>| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = theme::SPACE_1;
                ui.label(
                    egui::RichText::new(t!("home.hero_title"))
                        .size(theme::FONT_PAGE_TITLE)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        egui::RichText::new(summary.as_ref())
                            .size(theme::FONT_BODY)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.label(
                        egui::RichText::new("·")
                            .size(theme::FONT_BODY)
                            .color(theme::TEXT_DISABLED),
                    );
                    let link = ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(t!("home.change_folder_link"))
                                    .size(theme::FONT_BODY)
                                    .color(theme::ACCENT_TEXT),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if link.clicked() {
                        *action = Some(HomeAction::ChooseFolder);
                    }
                });
            });
        };
        if stacked {
            render_title(ui, action);
            ui.add_space(theme::SPACE_3);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                render_buttons(ui, action);
            });
        } else {
            ui.horizontal(|ui| {
                render_title(ui, action);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                    render_buttons(ui, action);
                });
            });
        }
    }

    fn home_grid(&mut self, ui: &mut egui::Ui, action: &mut Option<HomeAction>) {
        if let Some(error) = &self.home.error {
            crate::ui_kit::inset_card(ui, theme::SPACE_3, |ui| {
                ui.horizontal(|ui| {
                    crate::ui_kit::status_pill(
                        ui,
                        crate::ui_kit::Tone::Error,
                        &t!("home.unreadable"),
                        true,
                    );
                    ui.label(egui::RichText::new(error).color(theme::ERROR));
                });
            });
            ui.add_space(theme::SPACE_3);
        }
        let shown = visible(
            &self.home.cards,
            &self.home.search,
            self.home.sort,
            self.home.aspect,
        );
        if shown.is_empty() {
            if self.home.scan.is_some() {
                ui.add_space(theme::SPACE_6 * 2.0);
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.add_space(theme::SPACE_2);
                    ui.label(
                        egui::RichText::new(t!("home.loading"))
                            .size(theme::FONT_BODY)
                            .color(theme::TEXT_SECONDARY),
                    );
                });
                return;
            }
            let cards_empty = self.home.cards.is_empty();
            ui.add_space(theme::SPACE_6);
            ui.vertical_centered(|ui| {
                if cards_empty {
                    let max_w = ui.available_width().min(420.0);
                    ui.allocate_ui(egui::vec2(max_w, 0.0), |ui| {
                        crate::ui_kit::card(ui, theme::SPACE_5, |ui| {
                            ui.vertical_centered(|ui| {
                                let (ir, _) = ui.allocate_exact_size(
                                    egui::Vec2::splat(36.0),
                                    egui::Sense::hover(),
                                );
                                crate::ui_kit::icons::film(ui.painter(), ir, theme::TEXT_DISABLED);
                                ui.add_space(theme::SPACE_2);
                                ui.label(
                                    egui::RichText::new(t!("home.empty_title"))
                                        .size(theme::FONT_MODAL_TITLE)
                                        .strong()
                                        .color(theme::TEXT_PRIMARY),
                                );
                                ui.add_space(theme::SPACE_1);
                                ui.label(
                                    egui::RichText::new(t!("home.empty_hint"))
                                        .size(theme::FONT_BODY)
                                        .color(theme::TEXT_SECONDARY),
                                );
                                ui.add_space(theme::SPACE_4);
                                if crate::ui_kit::primary_icon_button(
                                    ui,
                                    crate::ui_kit::icons::plus,
                                    t!("home.new_project").into_owned(),
                                    true,
                                    theme::CTA_HEIGHT,
                                )
                                .clicked()
                                {
                                    *action = Some(HomeAction::NewProject);
                                }
                            });
                        });
                    });
                } else {
                    ui.label(
                        egui::RichText::new(t!("home.no_match"))
                            .size(theme::FONT_SECTION)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(theme::SPACE_2);
                    if crate::ui_kit::ghost_button(ui, t!("home.clear_filters")).clicked() {
                        self.home.search.clear();
                        self.home.aspect = None;
                    }
                }
            });
            return;
        }
        let home = &self.home;
        let avail_w = ui.available_width();
        let columns = ((avail_w + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP))
            .floor()
            .max(1.0) as usize;
        let card_w = ((avail_w - CARD_GAP * columns.saturating_sub(1) as f32) / columns as f32)
            .max(CARD_MIN_WIDTH);
        let today = local_day_number(SystemTime::now());
        for row in shown.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                for &index in row {
                    if let Some(chosen) = card_ui(ui, &home.cards[index], card_w, today) {
                        *action = Some(chosen);
                    }
                }
            });
            ui.add_space(CARD_GAP);
        }
    }

    fn run_home_action(&mut self, action: HomeAction) {
        self.home.error = None;
        match action {
            HomeAction::NewProject => self.create_new_project(),
            HomeAction::ImportProject => {
                self.spawn_file_dialog(DialogKind::ImportProject, |dlg| {
                    dlg.add_filter(t!("file_filter.project"), &[projects::PROJECT_EXTENSION])
                        .pick_file()
                });
            }
            HomeAction::ChooseFolder => {
                self.spawn_file_dialog(DialogKind::ProjectsFolder, |dlg| dlg.pick_folder());
            }
            HomeAction::OpenSettings => {
                self.open_settings(settings_dialog::Section::General);
            }
            HomeAction::Open(file) => self.request_project_switch(ProjectSwitch::OpenPath(file)),
            HomeAction::Rename(file) => {
                self.home.rename = Some(RenameDialog {
                    name: projects::project_name(&file),
                    file,
                    error: None,
                });
            }
            HomeAction::Duplicate(file) => {
                match projects::duplicate_project(&file, &t!("home.copy_suffix")) {
                    Ok(_) => self.home.invalidate(),
                    Err(e) => self.home.error = Some(fs_error_message(&e)),
                }
            }
            HomeAction::Delete(file) => self.home.confirm_delete = Some(file),
            HomeAction::Reveal(file) => {
                if let Err(e) = reveal_in_file_manager(file.parent().unwrap_or(&file)) {
                    self.home.error = Some(t!("home.fs_error", error = e).into_owned());
                }
            }
        }
    }

    fn show_rename_dialog(&mut self, ctx: &egui::Context) {
        let ai_busy = self
            .home
            .rename
            .as_ref()
            .is_some_and(|dialog| self.ai_project_busy(&dialog.file));
        let Some(dialog) = self.home.rename.as_mut() else {
            return;
        };
        let mut open = true;
        let mut footer_confirm = false;
        let mut body_confirm = false;
        let mut cancel = false;
        let mut footer = |ui: &mut egui::Ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                footer_confirm |=
                    crate::ui_kit::primary_button(ui, t!("home.rename"), true).clicked();
                cancel |= crate::ui_kit::secondary_button(ui, t!("common.cancel"), true).clicked();
            });
        };
        crate::ui_kit::modal_shell(
            ctx,
            "home_rename",
            &t!("home.rename_title"),
            egui::vec2(420.0, 190.0),
            &mut open,
            Some(&mut footer),
            |ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut dialog.name)
                        .desired_width(ui.available_width()),
                );
                if ui.ctx().memory(|m| m.focused().is_none()) {
                    edit.request_focus();
                }
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    body_confirm = true;
                }
                if let Some(error) = &dialog.error {
                    ui.add_space(theme::SPACE_2);
                    ui.label(
                        egui::RichText::new(error)
                            .size(theme::FONT_BODY)
                            .color(theme::ERROR),
                    );
                }
            },
        );
        let confirm = footer_confirm || body_confirm;
        let mut renamed = false;
        if confirm && ai_busy {
            dialog.error = Some(t!("home.rename_busy_ai").into_owned());
        } else if confirm {
            match projects::rename_project(&dialog.file, &dialog.name) {
                Ok(_) => renamed = true,
                Err(e) => dialog.error = Some(fs_error_message(&e)),
            }
        }
        if renamed {
            let path = dialog.file.clone();
            self.release_ai_project(&path);
        }
        if renamed || cancel || !open {
            self.home.rename = None;
        }
        if renamed {
            self.home.invalidate();
        }
    }

    fn show_delete_dialog(&mut self, ctx: &egui::Context) {
        let Some(file) = self.home.confirm_delete.clone() else {
            return;
        };
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        let title = t!("home.delete_title", name = projects::project_name(&file)).into_owned();
        let mut footer = |ui: &mut egui::Ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_2;
                confirm |= crate::ui_kit::destructive_button(ui, t!("home.delete")).clicked();
                cancel |= crate::ui_kit::secondary_button(ui, t!("common.cancel"), true).clicked();
            });
        };
        crate::ui_kit::modal_shell(
            ctx,
            "home_delete",
            &title,
            egui::vec2(440.0, 190.0),
            &mut open,
            Some(&mut footer),
            |ui| {
                ui.label(
                    egui::RichText::new(t!("home.delete_detail"))
                        .size(theme::FONT_BODY)
                        .color(theme::TEXT_SECONDARY),
                );
            },
        );
        if confirm && self.ai_project_busy(&file) {
            self.home.error = Some(t!("home.delete_busy_ai").into_owned());
        } else if confirm {
            self.release_ai_project(&file);
            match projects::delete_project(&file) {
                Ok(()) => self.home.invalidate(),
                Err(e) => self.home.error = Some(fs_error_message(&e)),
            }
        }
        if confirm || cancel || !open {
            self.home.confirm_delete = None;
        }
    }

    fn import_dropped_projects(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case(projects::PROJECT_EXTENSION))
                })
                .collect()
        });
        if let Some(src) = dropped.first() {
            self.import_and_open_project(src);
        }
    }

    fn report_project_error(&mut self, message: String) {
        match self.screen {
            Screen::Home => self.home.error = Some(message),
            Screen::Editor => self.project_error = Some(message),
        }
    }

    /// `Progetto_NN` in the projects folder, created and opened at once.
    pub(crate) fn create_new_project(&mut self) {
        let Some(root) = self.settings.projects_dir() else {
            self.report_project_error(t!("home.no_folder").into_owned());
            return;
        };
        let name = projects::next_project_name(&root, &t!("home.new_project_prefix"));
        match projects::create_project(&root, &name) {
            Ok(file) => self.load_project_from(file),
            Err(e) => self.report_project_error(fs_error_message(&e)),
        }
    }

    /// A project file from anywhere becomes a project of the Home, then opens.
    pub(crate) fn import_and_open_project(&mut self, src: &Path) {
        let Some(root) = self.settings.projects_dir() else {
            self.report_project_error(t!("home.no_folder").into_owned());
            return;
        };
        match projects::import_project(src, &root) {
            Ok(file) => {
                self.home.invalidate();
                self.request_project_switch(ProjectSwitch::OpenPath(file));
            }
            Err(e) => self.report_project_error(fs_error_message(&e)),
        }
    }

    /// Called once the project is saved: the editor is left empty.
    pub(crate) fn close_project_to_home(&mut self) {
        self.new_project();
        self.mark_clean_exit();
        self.screen = Screen::Home;
        self.home.invalidate();
    }

    pub(crate) fn enter_editor(&mut self, project: PathBuf) {
        self.screen = Screen::Editor;
        self.settings.open_project = Some(project);
        self.persist_settings();
    }

    /// At startup with nothing to open: the Home, unless the last run ended
    /// with a project open, which is then reopened from its last save.
    pub(crate) fn start_on_home_or_recover(&mut self) {
        self.screen = Screen::Home;
        let Some(path) = self.settings.open_project.clone() else {
            return;
        };
        let _ = std::fs::remove_file(vv_core::persistence::temp_path(&path));
        self.load_project_from(path.clone());
        if self.session.path() == Some(path.as_path()) {
            self.recovered_project = Some(projects::project_name(&path));
        } else {
            self.project_error = None;
            self.mark_clean_exit();
        }
    }

    pub(crate) fn show_recovery_notice(&mut self, ctx: &egui::Context) {
        let Some(name) = self.recovered_project.clone() else {
            return;
        };
        let mut open = true;
        let mut close = false;
        let mut footer = |ui: &mut egui::Ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = crate::ui_kit::primary_button(ui, t!("common.close"), true).clicked();
            });
        };
        crate::ui_kit::modal_shell(
            ctx,
            "recovered_project",
            &t!("project.recovered_title"),
            egui::vec2(420.0, 180.0),
            &mut open,
            Some(&mut footer),
            |ui| {
                ui.label(
                    egui::RichText::new(t!("project.recovered", name = name))
                        .size(theme::FONT_BODY)
                        .color(theme::TEXT_SECONDARY),
                );
            },
        );
        if close || !open {
            self.recovered_project = None;
        }
    }

    /// From the top bar: the folder and the file follow the new name, and
    /// so do the media copied inside the folder.
    pub(crate) fn rename_open_project(&mut self, new_name: &str) {
        let Some(old_file) = self.session.path().map(Path::to_path_buf) else {
            return;
        };
        if self.ai_project_busy(&old_file) {
            self.project_error = Some(
                "Wait for AI generation to finish or cancel its jobs before renaming the project"
                    .into(),
            );
            return;
        }
        self.release_ai_project(&old_file);
        if projects::project_name(&old_file) == new_name.trim() || !self.flush_autosave() {
            return;
        }
        let managed = self
            .settings
            .projects_dir()
            .is_some_and(|root| projects::is_in_projects_folder(&old_file, &root));
        let renamed = if managed {
            projects::rename_project(&old_file, new_name)
        } else {
            projects::rename_loose_file(&old_file, new_name)
        };
        let new_file = match renamed {
            Ok(file) => file,
            Err(e) => {
                self.project_error = Some(fs_error_message(&e));
                return;
            }
        };
        crate::ai_sequence::portable::rebase(&mut self.session.project, &old_file, &new_file);
        if let (Some(old_dir), Some(new_dir)) = (old_file.parent(), new_file.parent()) {
            projects::rebase_media_paths(&mut self.session.project, old_dir, new_dir);
        }
        self.session.set_path(Some(new_file.clone()));
        self.settings.recent_projects.retain(|p| p != &old_file);
        self.remember_recent_project(new_file.clone());
        self.enter_editor(new_file);
        self.media_pool_state.invalidate_offline();
        if let (Some(render_ahead), Some(timeline_id)) = (&self.render_ahead, self.timeline_id) {
            render_ahead.update_project(&self.session.project, timeline_id);
        }
    }
}

pub(crate) fn abbreviate_home(path: &Path) -> String {
    let raw = path.display().to_string();
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        let home_str = PathBuf::from(home).display().to_string();
        let trimmed = home_str.trim_end_matches('/');
        if !trimmed.is_empty() {
            if raw == trimmed {
                return "~".to_owned();
            }
            if let Some(rest) = raw.strip_prefix(trimmed)
                && rest.starts_with('/')
            {
                return format!("~{rest}");
            }
        }
    }
    raw
}

fn home_secondary_cta(ui: &mut egui::Ui, label: &str, height: f32) -> egui::Response {
    let font = egui::FontId::proportional(theme::FONT_BODY);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, theme::TEXT_PRIMARY);
    let size = egui::vec2(galley.size().x + theme::SPACE_4 * 2.0, height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if response.is_pointer_button_down_on() {
        theme::BG_SELECTED
    } else if response.hovered() {
        theme::BG_RAISED_HOVER
    } else {
        theme::BG_RAISED
    };
    let stroke = if response.hovered() {
        theme::BORDER_STRONG
    } else {
        theme::BORDER_SUBTLE
    };
    ui.painter().rect(
        rect,
        theme::RADIUS_CONTROL,
        fill,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() * 0.5, galley, theme::TEXT_PRIMARY);
    response
}

fn paint_cover_pill(
    painter: &egui::Painter,
    anchor: egui::Pos2,
    align: egui::Align2,
    text: &str,
) {
    let font = egui::FontId::proportional(theme::FONT_SMALL);
    let galley = painter.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE);
    let pad = egui::vec2(6.0, 2.0);
    let size = galley.size() + pad * 2.0;
    let min = egui::pos2(
        match align.x() {
            egui::Align::Min => anchor.x,
            egui::Align::Center => anchor.x - size.x * 0.5,
            egui::Align::Max => anchor.x - size.x,
        },
        match align.y() {
            egui::Align::Min => anchor.y,
            egui::Align::Center => anchor.y - size.y * 0.5,
            egui::Align::Max => anchor.y - size.y,
        },
    );
    let rect = egui::Rect::from_min_size(min, size);
    painter.rect_filled(
        rect,
        theme::RADIUS_TAG,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 148),
    );
    painter.galley(rect.min + pad, galley, egui::Color32::WHITE);
}

fn ratio_badge_text(aspect: Aspect) -> Option<Cow<'static, str>> {
    match aspect {
        Aspect::Wide => Some("16:9".into()),
        Aspect::Vertical => Some("9:16".into()),
        Aspect::Square => Some("1:1".into()),
        Aspect::Classic => Some("4:3".into()),
        Aspect::Other => None,
        Aspect::Undefined => Some(t!("home.ratio_empty")),
    }
}

fn paint_cover_texture(
    ui: &egui::Ui,
    cover_rect: egui::Rect,
    texture: &egui::TextureHandle,
    corner: egui::CornerRadius,
) {
    let size = texture.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let cover_ratio = cover_rect.width() / cover_rect.height();
    let tex_ratio = size.x / size.y;
    let sized = egui::load::SizedTexture::from_handle(texture);
    if tex_ratio < cover_ratio * 0.88 || tex_ratio > cover_ratio * 1.15 {
        // Fill the frame with a dimmed cropped backdrop so vertical covers never sit in flat black bars.
        let fill_scale = (cover_rect.width() / size.x).max(cover_rect.height() / size.y);
        let draw_size = size * fill_scale;
        let uv_w = (cover_rect.width() / draw_size.x).clamp(0.0, 1.0);
        let uv_h = (cover_rect.height() / draw_size.y).clamp(0.0, 1.0);
        let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2(uv_w, uv_h));
        egui::Image::new(sized)
            .uv(uv)
            .tint(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 68))
            .corner_radius(corner)
            .paint_at(ui, cover_rect);
        let fit_scale = (cover_rect.width() / size.x).min(cover_rect.height() / size.y);
        let fit_rect = egui::Rect::from_center_size(cover_rect.center(), size * fit_scale);
        egui::Image::new(sized).paint_at(ui, fit_rect);
    } else {
        let fill_scale = (cover_rect.width() / size.x).max(cover_rect.height() / size.y);
        let draw_size = size * fill_scale;
        let uv_w = (cover_rect.width() / draw_size.x).clamp(0.0, 1.0);
        let uv_h = (cover_rect.height() / draw_size.y).clamp(0.0, 1.0);
        let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2(uv_w, uv_h));
        egui::Image::new(sized)
            .uv(uv)
            .corner_radius(corner)
            .paint_at(ui, cover_rect);
    }
}

fn card_ui(
    ui: &mut egui::Ui,
    card: &HomeCard,
    card_w: f32,
    today: i64,
) -> Option<HomeAction> {
    let summary = &card.summary;
    let cover_h = (card_w * 9.0 / 16.0).round();
    let card_h = cover_h + CARD_META_HEIGHT;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click());
    let hovered = response.hovered();
    let menu_id = ui.id().with(("home_card_menu", &summary.file));
    let menu_open = egui::Popup::is_id_open(ui.ctx(), menu_id);

    let bg = if hovered {
        theme::BG_RAISED
    } else {
        theme::BG_PANEL
    };
    let border = if hovered {
        theme::BORDER_STRONG
    } else {
        theme::BORDER_SUBTLE
    };
    let radius = theme::RADIUS_MODAL as u8;
    let cover_corner = egui::CornerRadius {
        nw: radius,
        ne: radius,
        sw: 0,
        se: 0,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS_MODAL, bg);

    let cover_rect = egui::Rect::from_min_size(rect.min, egui::vec2(card_w, cover_h));
    painter.rect_filled(cover_rect, cover_corner, theme::BG_INSET);
    match &card.cover {
        Some(texture) => {
            paint_cover_texture(ui, cover_rect, texture, cover_corner);
        }
        None => {
            let icon_rect = egui::Rect::from_center_size(
                cover_rect.center() - egui::vec2(0.0, 8.0),
                egui::Vec2::splat(22.0),
            );
            crate::ui_kit::icons::film(painter, icon_rect, theme::TEXT_DISABLED);
            painter.text(
                cover_rect.center() + egui::vec2(0.0, 14.0),
                egui::Align2::CENTER_CENTER,
                t!("home.no_media"),
                egui::FontId::proportional(theme::FONT_SMALL),
                theme::TEXT_DISABLED,
            );
        }
    }
    painter.hline(
        cover_rect.x_range(),
        cover_rect.bottom(),
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE),
    );

    if card.cover.is_some()
        && let Some(ratio_label) = ratio_badge_text(summary.aspect)
    {
        paint_cover_pill(
            painter,
            cover_rect.left_top() + egui::vec2(theme::SPACE_2, theme::SPACE_2),
            egui::Align2::LEFT_TOP,
            &ratio_label,
        );
    }
    if let Some(duration) = summary.duration_secs {
        paint_cover_pill(
            painter,
            cover_rect.right_bottom() - egui::vec2(theme::SPACE_2, theme::SPACE_2),
            egui::Align2::RIGHT_BOTTOM,
            &format_duration(duration),
        );
    }

    let mut chosen = None;
    let menu_rect = egui::Rect::from_min_size(
        egui::pos2(
            cover_rect.right() - theme::SPACE_2 - 26.0,
            cover_rect.top() + theme::SPACE_2,
        ),
        egui::vec2(26.0, 22.0),
    );
    let pointer_in_card = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| rect.contains(p));
    let show_menu_btn = hovered || menu_open || pointer_in_card;
    let menu_resp = ui
        .interact(menu_rect, menu_id.with("btn"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(t!("home.card_menu"));
    if show_menu_btn || menu_resp.hovered() {
        let menu_bg = if menu_resp.hovered() || menu_open {
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 195)
        } else {
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 148)
        };
        ui.painter().rect_filled(menu_rect, theme::RADIUS_TAG, menu_bg);
        crate::ui_kit::icons::more(
            ui.painter(),
            egui::Rect::from_center_size(menu_rect.center(), egui::Vec2::splat(13.0)),
            egui::Color32::WHITE,
        );
    }
    egui::Popup::menu(&menu_resp)
        .id(menu_id)
        .show(|ui| card_menu(ui, &summary.file, &mut chosen));
    response.context_menu(|ui| card_menu(ui, &summary.file, &mut chosen));

    // Explicit vertical stack avoids egui inheriting horizontal flow from the grid row.
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 14.0, cover_rect.bottom() + 12.0),
        egui::pos2(rect.right() - 14.0, rect.bottom() - 12.0),
    );
    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    text_ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            let date_text = summary
                .modified
                .map(|m| format_relative_date(m, today))
                .unwrap_or_default();
            let date_font = egui::FontId::proportional(theme::FONT_BODY);
            let date_w = if date_text.is_empty() {
                0.0
            } else {
                ui.painter()
                    .layout_no_wrap(date_text.clone(), date_font.clone(), theme::TEXT_DISABLED)
                    .size()
                    .x
                    + theme::SPACE_2
            };
            let name_w = (ui.available_width() - date_w).max(40.0);
            ui.allocate_ui_with_layout(
                egui::vec2(name_w, 18.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&summary.name)
                                .strong()
                                .size(theme::FONT_SECTION)
                                .color(theme::TEXT_PRIMARY),
                        )
                        .truncate()
                        .selectable(false),
                    );
                },
            );
            if !date_text.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(date_text)
                                .size(theme::FONT_BODY)
                                .color(theme::TEXT_DISABLED),
                        )
                        .selectable(false),
                    );
                });
            }
        });
        match &summary.error {
            Some(error) => {
                crate::ui_kit::status_pill(
                    ui,
                    crate::ui_kit::Tone::Error,
                    &t!("home.unreadable"),
                    true,
                )
                .on_hover_text(error);
            }
            None => {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format_size(summary.size_bytes))
                            .size(theme::FONT_BODY)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .truncate()
                    .selectable(false),
                );
            }
        }
    });

    ui.painter().rect_stroke(
        rect,
        theme::RADIUS_MODAL,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if chosen.is_none() && response.clicked() && !menu_resp.clicked() && !menu_resp.hovered() {
        chosen = Some(HomeAction::Open(summary.file.clone()));
    }
    chosen
}

fn card_menu(ui: &mut egui::Ui, file: &Path, chosen: &mut Option<HomeAction>) {
    let entries = [
        (t!("home.open"), HomeAction::Open(file.to_path_buf())),
        (t!("home.rename"), HomeAction::Rename(file.to_path_buf())),
        (
            t!("home.duplicate"),
            HomeAction::Duplicate(file.to_path_buf()),
        ),
        (t!("home.delete"), HomeAction::Delete(file.to_path_buf())),
        (t!("home.reveal"), HomeAction::Reveal(file.to_path_buf())),
    ];
    for (label, action) in entries {
        if ui.button(label).clicked() {
            *chosen = Some(action);
            ui.close();
        }
    }
}

pub(crate) fn reveal_in_file_manager(dir: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    let mut child = std::process::Command::new(program).arg(dir).spawn()?;
    // Reaped in the background, or it would linger as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

fn format_duration(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let (hours, minutes, seconds) = (total / 3600, total % 3600 / 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn local_day_number(time: SystemTime) -> i64 {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (y, m, d, _, _) = local_time(secs);
    days_from_civil(y, m, d)
}

fn format_relative_date(time: SystemTime, today: i64) -> String {
    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (year, month, day, _, _) = local_time(secs);
    let day_num = days_from_civil(year, month, day);
    if day_num == today {
        t!("home.today").into_owned()
    } else if day_num == today - 1 {
        t!("home.yesterday").into_owned()
    } else {
        let month_name = match month {
            1 => t!("home.month_short_1"),
            2 => t!("home.month_short_2"),
            3 => t!("home.month_short_3"),
            4 => t!("home.month_short_4"),
            5 => t!("home.month_short_5"),
            6 => t!("home.month_short_6"),
            7 => t!("home.month_short_7"),
            8 => t!("home.month_short_8"),
            9 => t!("home.month_short_9"),
            10 => t!("home.month_short_10"),
            11 => t!("home.month_short_11"),
            _ => t!("home.month_short_12"),
        };
        format!("{day} {month_name}")
    }
}

#[cfg(unix)]
fn local_time(secs: i64) -> (i64, u32, u32, u32, u32) {
    let time = secs as libc::time_t;
    // SAFETY: `tm` is plain data, `localtime_r` only writes into it.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&time, &mut tm) }.is_null() {
        return utc_time(secs);
    }
    (
        i64::from(tm.tm_year) + 1900,
        (tm.tm_mon + 1) as u32,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
    )
}

#[cfg(windows)]
fn local_time(secs: i64) -> (i64, u32, u32, u32, u32) {
    let time = secs as libc::time_t;
    // SAFETY: `tm` is plain data, `localtime_s` only writes into it.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_s(&mut tm, &time) } != 0 {
        return utc_time(secs);
    }
    (
        i64::from(tm.tm_year) + 1900,
        (tm.tm_mon + 1) as u32,
        tm.tm_mday as u32,
        tm.tm_hour as u32,
        tm.tm_min as u32,
    )
}

#[cfg(not(any(unix, windows)))]
fn local_time(secs: i64) -> (i64, u32, u32, u32, u32) {
    utc_time(secs)
}

/// Howard Hinnant's `civil_from_days`.
fn utc_time(secs: i64) -> (i64, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        year,
        month,
        day,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
    )
}

#[cfg(test)]
#[path = "tests/home.rs"]
mod tests;
