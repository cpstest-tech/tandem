//! Portable project bundler: copies external media into `<dest>/media/` and
//! writes a self-contained `.tandem` file without touching the originals.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use vv_core::Project;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BundleReport {
    pub project_file: PathBuf,
    pub copied: usize,
    pub deduplicated: usize,
    pub skipped_missing: usize,
}

fn unique_filename(dir: &Path, file_name: &str, used: &mut HashSet<String>) -> PathBuf {
    let lower = file_name.to_ascii_lowercase();
    if used.insert(lower) {
        return dir.join(file_name);
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "media".to_owned());
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut n = 1usize;
    loop {
        let candidate = format!("{stem}_{n}{ext}");
        if used.insert(candidate.to_ascii_lowercase()) {
            return dir.join(candidate);
        }
        n += 1;
    }
}

pub(crate) fn bundle_project(
    project: &Project,
    dest_dir: &Path,
    project_name: &str,
) -> Result<BundleReport, String> {
    let safe_name = crate::export_plan::sanitize_name(project_name);
    let media_dir = dest_dir.join("media");
    std::fs::create_dir_all(&media_dir).map_err(|e| e.to_string())?;

    let mut bundled = project.clone();
    let mut copied_map: HashMap<PathBuf, PathBuf> = HashMap::new();
    let mut used_names: HashSet<String> = HashSet::new();
    let mut copied = 0usize;
    let mut deduplicated = 0usize;
    let mut skipped_missing = 0usize;

    let ids: Vec<vv_core::MediaId> = bundled.media_pool.keys().collect();
    for id in ids {
        let (is_compound, src) = {
            let item = &bundled.media_pool[id];
            (item.compound.is_some(), item.path.clone())
        };
        if is_compound {
            continue;
        }
        if !src.is_file() {
            skipped_missing += 1;
            continue;
        }
        let key = std::fs::canonicalize(&src).unwrap_or_else(|_| src.clone());
        let dst = if let Some(existing) = copied_map.get(&key) {
            deduplicated += 1;
            existing.clone()
        } else {
            let fname = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "media.bin".to_owned());
            let target = unique_filename(&media_dir, &fname, &mut used_names);
            std::fs::copy(&src, &target)
                .map_err(|e| format!("failed to copy {}: {e}", src.display()))?;
            copied_map.insert(key, target.clone());
            copied += 1;
            target
        };
        bundled.media_pool[id].path = dst;
    }

    let project_file = dest_dir.join(format!("{safe_name}.tandem"));
    vv_core::save_project(&bundled, &project_file).map_err(|e| e.to_string())?;
    Ok(BundleReport {
        project_file,
        copied,
        deduplicated,
        skipped_missing,
    })
}

impl crate::VenturiApp {
    pub(crate) fn bundle_project_dialog(&mut self) {
        let Some(dest_dir) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        let name = self.project_label();
        match bundle_project(&self.session.project, &dest_dir, &name) {
            Ok(report) => {
                self.toast = Some((
                    t!(
                        "bundle.done",
                        copied = report.copied,
                        skipped = report.skipped_missing
                    )
                    .into_owned(),
                    std::time::Instant::now(),
                ));
            }
            Err(e) => {
                self.project_error = Some(e);
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/project_bundle.rs"]
mod tests;
