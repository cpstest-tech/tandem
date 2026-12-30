//! Local AI model inventory for Settings (Whisper, RVM, ISNet).

use std::path::{Path, PathBuf};

use crate::{theme, ui_kit};

pub(crate) struct ModelEntry {
    pub name: String,
    pub path: PathBuf,
    pub expected_mb: u32,
    pub actual_bytes: Option<u64>,
}

pub(crate) fn inventory(models_dir: &Path) -> Vec<ModelEntry> {
    let mut entries = Vec::new();
    for model in [vv_transcribe::Model::Small, vv_transcribe::Model::Turbo] {
        let path = vv_transcribe::model_path(models_dir, model);
        let actual_bytes = std::fs::metadata(&path).ok().map(|m| m.len());
        entries.push(ModelEntry {
            name: format!("Whisper ({})", model.file()),
            path,
            expected_mb: model.size_mb(),
            actual_bytes,
        });
    }
    for (label, model) in [
        ("Video matting (RVM)", &vv_matting::VIDEO_MODEL),
        ("Image cutout (ISNet)", &vv_matting::IMAGE_MODEL),
    ] {
        let path = models_dir.join(model.name());
        let actual_bytes = std::fs::metadata(&path).ok().map(|m| m.len());
        entries.push(ModelEntry {
            name: format!("{label} ({})", model.name()),
            path,
            expected_mb: model.size_mb(),
            actual_bytes,
        });
    }
    entries
}

pub(crate) fn total_installed_bytes(entries: &[ModelEntry]) -> u64 {
    entries.iter().filter_map(|e| e.actual_bytes).sum()
}

pub(crate) fn show_models_section(ui: &mut egui::Ui) {
    ui_kit::heading(ui, t!("settings.section_models"));
    ui.weak(t!("models.hint"));
    ui.add_space(theme::SPACE_2);

    let Some(dir) = crate::subtitles::models_dir() else {
        ui.colored_label(theme::WARNING, t!("models.dir_unavailable"));
        return;
    };
    ui.horizontal(|ui| {
        ui.weak(dir.display().to_string());
        if ui_kit::secondary_button(ui, t!("models.open_folder"), true).clicked() {
            let _ = std::fs::create_dir_all(&dir);
            let cmd = if cfg!(target_os = "macos") {
                "open"
            } else if cfg!(target_os = "windows") {
                "explorer"
            } else {
                "xdg-open"
            };
            let _ = std::process::Command::new(cmd).arg(&dir).spawn();
        }
    });
    ui.add_space(theme::SPACE_2);

    let entries = inventory(&dir);
    let total_mb = total_installed_bytes(&entries) as f64 / (1024.0 * 1024.0);
    ui.label(t!("models.total_used", size = format!("{total_mb:.1} MB")));
    ui.separator();

    for entry in entries {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(&entry.name).color(theme::TEXT_PRIMARY));
                let status = match entry.actual_bytes {
                    Some(bytes) => t!(
                        "models.installed",
                        size = format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
                    )
                    .into_owned(),
                    None => t!(
                        "models.missing",
                        size = format!("~{} MB", entry.expected_mb)
                    )
                    .into_owned(),
                };
                ui.weak(status);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if entry.actual_bytes.is_some()
                    && ui_kit::secondary_button(ui, t!("models.delete"), true).clicked()
                {
                    let _ = std::fs::remove_file(&entry.path);
                }
            });
        });
        ui.separator();
    }
}

#[cfg(test)]
#[path = "tests/models_manager.rs"]
mod tests;
