//! Rotating local project snapshots stored beside the project file.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use vv_core::Project;

const MAX_SNAPSHOTS: usize = 20;
const SNAPSHOT_DIR: &str = ".tandem-snapshots";

#[derive(Debug, Clone)]
pub(crate) struct SnapshotEntry {
    pub path: PathBuf,
    pub label: String,
    pub timestamp_secs: u64,
    pub size_bytes: u64,
}

#[derive(Default)]
pub(crate) struct State {
    pub open: bool,
    pub label: String,
    pub entries: Vec<SnapshotEntry>,
    pub message: Option<(bool, String)>,
}

pub(crate) fn snapshots_dir(project_path: &Path) -> Option<PathBuf> {
    let stem = project_path.file_stem()?.to_string_lossy();
    let parent = project_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Some(parent.join(SNAPSHOT_DIR).join(stem.as_ref()))
}

fn sanitize_label(label: &str) -> String {
    let cleaned: String = label
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let collapsed = cleaned.trim_matches('_');
    if collapsed.is_empty() {
        "manual".to_owned()
    } else {
        collapsed.chars().take(48).collect()
    }
}

pub(crate) fn save_snapshot(
    project: &Project,
    project_path: &Path,
    label: &str,
) -> Result<PathBuf, String> {
    let dir = snapshots_dir(project_path)
        .ok_or_else(|| "cannot determine snapshot directory".to_owned())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let safe = sanitize_label(label);
    let mut path = dir.join(format!("{ts}-{safe}.tandem"));
    let mut suffix = 1usize;
    while path.exists() {
        path = dir.join(format!("{ts}_{suffix}-{safe}.tandem"));
        suffix += 1;
    }
    vv_core::save_project(project, &path).map_err(|e| e.to_string())?;
    prune_snapshots(&dir, MAX_SNAPSHOTS);
    Ok(path)
}

pub(crate) fn list_snapshots(project_path: &Path) -> Vec<SnapshotEntry> {
    let Some(dir) = snapshots_dir(project_path) else {
        return Vec::new();
    };
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<SnapshotEntry> = read
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("tandem") {
                return None;
            }
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            let (ts_part, label_part) = stem.split_once('-').unwrap_or(("0", stem.as_str()));
            let ts_clean = ts_part.split('_').next().unwrap_or("0");
            let timestamp_secs = ts_clean.parse::<u64>().unwrap_or(0);
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            Some(SnapshotEntry {
                path,
                label: label_part.replace('_', " "),
                timestamp_secs,
                size_bytes,
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.timestamp_secs
            .cmp(&a.timestamp_secs)
            .then_with(|| b.path.cmp(&a.path))
    });
    entries
}

fn prune_snapshots(dir: &Path, keep: usize) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = read
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("tandem"))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    for stale in &files[..files.len() - keep] {
        let _ = std::fs::remove_file(stale);
    }
}

pub(crate) fn format_age(timestamp_secs: u64) -> String {
    if timestamp_secs == 0 {
        return String::new();
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let delta = now.saturating_sub(timestamp_secs);
    if delta < 60 {
        format!("{delta}s")
    } else if delta < 3600 {
        format!("{}m", delta / 60)
    } else if delta < 86_400 {
        format!("{}h", delta / 3600)
    } else {
        format!("{}d", delta / 86_400)
    }
}

impl crate::VenturiApp {
    pub(crate) fn create_project_snapshot(&mut self, label: &str) {
        let Some(path) = self.session.path().map(Path::to_path_buf) else {
            self.snapshots.message = Some((true, t!("snapshot.save_first").into_owned()));
            return;
        };
        match save_snapshot(&self.session.project, &path, label) {
            Ok(_) => {
                self.snapshots.entries = list_snapshots(&path);
                self.snapshots.message = Some((false, t!("snapshot.saved").into_owned()));
                self.toast = Some((t!("snapshot.saved").into_owned(), std::time::Instant::now()));
            }
            Err(e) => {
                self.snapshots.message = Some((true, e));
            }
        }
    }

    pub(crate) fn open_snapshots_modal(&mut self) {
        self.snapshots.message = None;
        self.snapshots.entries = self.session.path().map(list_snapshots).unwrap_or_default();
        self.snapshots.open = true;
    }

    pub(crate) fn show_snapshots_modal(&mut self, ctx: &egui::Context) {
        if !self.snapshots.open {
            return;
        }
        let mut open = self.snapshots.open;
        let mut restore_path: Option<PathBuf> = None;
        let mut save_label: Option<String> = None;
        let project_path = self.session.path().map(Path::to_path_buf);
        let title = t!("snapshot.title").into_owned();
        crate::ui_kit::modal_shell(
            ctx,
            "snapshots_modal",
            &title,
            egui::vec2(520.0, 420.0),
            &mut open,
            None,
            |ui| {
                if project_path.is_none() {
                    ui.colored_label(crate::theme::WARNING, t!("snapshot.save_first"));
                    return;
                }
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.snapshots.label)
                            .hint_text(t!("snapshot.label_hint"))
                            .desired_width(280.0),
                    );
                    if ui.button(t!("snapshot.save_now")).clicked() {
                        save_label = Some(std::mem::take(&mut self.snapshots.label));
                    }
                });
                if let Some((err, msg)) = &self.snapshots.message {
                    ui.colored_label(
                        if *err {
                            crate::theme::ERROR
                        } else {
                            crate::theme::SUCCESS
                        },
                        msg,
                    );
                }
                ui.separator();
                if self.snapshots.entries.is_empty() {
                    ui.weak(t!("snapshot.empty"));
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            for entry in &self.snapshots.entries {
                                ui.horizontal(|ui| {
                                    ui.label(&entry.label);
                                    ui.weak(format!(
                                        "{} · {} KB",
                                        format_age(entry.timestamp_secs),
                                        entry.size_bytes.div_ceil(1024)
                                    ));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button(t!("snapshot.restore")).clicked() {
                                                restore_path = Some(entry.path.clone());
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                            }
                        });
                }
            },
        );
        self.snapshots.open = open;
        if let Some(label) = save_label {
            self.create_project_snapshot(&label);
        }
        if let Some(snap_path) = restore_path
            && let Some(current_path) = self.session.path().map(Path::to_path_buf)
        {
            let _ = save_snapshot(&self.session.project, &current_path, "before-restore");
            match vv_core::load_project(&snap_path) {
                Ok(project) => {
                    self.session.replace_project(project, Some(current_path));
                    self.reset_for_replaced_project();
                    self.snapshots.open = false;
                    self.toast = Some((
                        t!("snapshot.restored").into_owned(),
                        std::time::Instant::now(),
                    ));
                }
                Err(e) => {
                    self.snapshots.message = Some((true, e.to_string()));
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/snapshots.rs"]
mod tests;
