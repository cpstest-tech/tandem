//! Saving and loading the project in RON.

use crate::model::Project;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static SAVE: AtomicU64 = AtomicU64::new(0);

/// Bumped whenever a file needs a step in `migrate` to load right.
pub const CURRENT_FORMAT_VERSION: u32 = 5;

#[derive(Debug, thiserror::Error)]
pub enum PersistenceError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("RON error: {0}")]
    Ron(#[from] ron::Error),
    #[error("RON error: {0}")]
    RonParse(#[from] ron::error::SpannedError),
    #[error(
        "saved by a newer version of Tandem (format {found}, this one reads up to {supported})"
    )]
    NewerFormat { found: u32, supported: u32 },
    #[error("this project is already open in another Tandem window")]
    AlreadyOpen,
}

pub(crate) fn serialize_current_format_version<S: serde::Serializer>(
    _: &u32,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_u32(CURRENT_FORMAT_VERSION)
}

pub fn project_to_string(project: &Project) -> Result<String, PersistenceError> {
    Ok(ron::ser::to_string_pretty(
        project,
        ron::ser::PrettyConfig::default(),
    )?)
}

pub fn save_project(project: &Project, path: &Path) -> Result<(), PersistenceError> {
    let contents = project_to_string(project)?;
    let target = resolve_links(path);
    // The rename needs only the folder's permission: opening for write first
    // keeps a read-only file from being silently replaced.
    let existing = match std::fs::OpenOptions::new().write(true).open(&target) {
        Ok(file) => Some(file),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let dir = match target.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let (tmp, file) = create_temp(dir, existing.is_some())?;
    #[cfg(unix)]
    if let Some(existing) = &existing
        && let Ok(meta) = existing.metadata()
    {
        let _ = file.set_permissions(meta.permissions());
    }
    drop(existing);
    let written =
        write_synced(file, contents.as_bytes()).and_then(|()| std::fs::rename(&tmp, &target));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    // The rename itself is durable only once the directory is synced.
    #[cfg(unix)]
    if let Ok(dir) = File::open(dir) {
        let _ = dir.sync_all();
    }
    Ok(())
}

/// Follows symlinks at `path` so atomic rename replaces the target, not the link.
pub fn resolve_links(path: &Path) -> PathBuf {
    let mut resolved = path.to_path_buf();
    for _ in 0..16 {
        let Ok(target) = std::fs::read_link(&resolved) else {
            break;
        };
        resolved = if target.is_absolute() {
            target
        } else {
            resolved
                .parent()
                .map_or(target.clone(), |dir| dir.join(target))
        };
    }
    resolved
}

fn create_temp(dir: &Path, private: bool) -> std::io::Result<(PathBuf, File)> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    loop {
        let tmp = dir.join(format!(
            ".vvproj-save.{}.{}.tmp",
            std::process::id(),
            SAVE.fetch_add(1, Ordering::Relaxed)
        ));
        match options.open(&tmp) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            opened => return opened.map(|file| (tmp, file)),
        }
    }
}

fn write_synced(mut file: File, contents: &[u8]) -> std::io::Result<()> {
    file.write_all(contents)?;
    file.sync_all()
}

/// Written beside `path` and renamed over it: a crash mid-write leaves the
/// previous file whole.
pub fn write_atomic(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let target = resolve_links(path);
    let dir = match target.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let (tmp, file) = create_temp(dir, target.exists())?;
    #[cfg(unix)]
    if let Ok(meta) = std::fs::metadata(&target) {
        let _ = file.set_permissions(meta.permissions());
    }
    let written = write_synced(file, contents).and_then(|()| std::fs::rename(&tmp, &target));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written?;
    #[cfg(unix)]
    if let Ok(dir) = File::open(dir) {
        let _ = dir.sync_all();
    }
    Ok(())
}

pub fn temp_path(path: &Path) -> PathBuf {
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(".tmp");
    path.with_file_name(name)
}

/// Read before the project itself, so a file from a newer version is told
/// apart from a broken one.
#[derive(serde::Deserialize)]
#[serde(rename = "Project")]
struct VersionProbe {
    #[serde(default)]
    format_version: u32,
}

pub fn load_project(path: &Path) -> Result<Project, PersistenceError> {
    let contents = std::fs::read_to_string(path)?;
    project_from_str(&contents)
}

/// `format_version` is written first: read from the head, since probing the
/// whole file with `VersionProbe` costs seconds on a big project (ron skips
/// the unknown fields slowly).
fn head_format_version(contents: &str) -> Option<u32> {
    let head = contents.trim_start().strip_prefix('(')?.trim_start();
    let rest = head.strip_prefix("format_version")?.trim_start();
    let digits = rest.strip_prefix(':')?.trim_start();
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end].parse().ok()
}

pub fn project_from_str(contents: &str) -> Result<Project, PersistenceError> {
    let newer = |found: u32| PersistenceError::NewerFormat {
        found,
        supported: CURRENT_FORMAT_VERSION,
    };
    let head = head_format_version(contents);
    if let Some(found) = head.filter(|&v| v > CURRENT_FORMAT_VERSION) {
        return Err(newer(found));
    }
    let mut project: Project = match ron::from_str(contents) {
        Ok(project) => project,
        Err(e) => {
            let found = ron::from_str::<VersionProbe>(contents).map_or(0, |p| p.format_version);
            return Err(if found > CURRENT_FORMAT_VERSION {
                newer(found)
            } else {
                e.into()
            });
        }
    };
    let found = head
        .unwrap_or_else(|| ron::from_str::<VersionProbe>(contents).map_or(0, |p| p.format_version));
    migrate(&mut project, found);
    // `Clip::rate` is derived from the fps: recomputing it here fixes
    // projects saved before the field existed (clips at an fps different
    // from the timeline's, out of sync).
    project.refresh_clip_rates();
    Ok(project)
}

/// Brings a project read from format `from` up to the current one.
fn migrate(project: &mut Project, from: u32) {
    // 0 → 1 introduced the version, 1 → 2 the text style, 2 → 3 the text
    // animations, 4 → 5 the audio splices: serde defaults fill older files.
    debug_assert!(from <= CURRENT_FORMAT_VERSION);
    if from < 4 {
        crate::fx::mark_effects_tracks(project);
    }
    project.set_format_version(CURRENT_FORMAT_VERSION);
}

#[cfg(test)]
#[path = "tests/persistence.rs"]
mod tests;
