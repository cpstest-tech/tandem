//! Keeps a project from being open twice, where one save would overwrite
//! the other's.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vv_core::PersistenceError;

/// Released when the last clone goes. Not `held` where the folder does not
/// allow a lock: not being able to lock never stops the user from working.
#[derive(Clone, Default)]
pub struct ProjectLock {
    project: Option<PathBuf>,
    held: Option<Arc<Held>>,
}

struct Held {
    lock_path: PathBuf,
    file: Option<File>,
}

impl Drop for Held {
    fn drop(&mut self) {
        let Some(file) = self.file.take() else {
            return;
        };
        #[cfg(unix)]
        {
            if is_lock_file(&file, &self.lock_path) {
                let _ = std::fs::remove_file(&self.lock_path);
            }
            drop(file);
        }
        #[cfg(not(unix))]
        {
            let removable = file.metadata().is_ok_and(|m| m.len() == 0)
                && std::fs::symlink_metadata(&self.lock_path).is_ok_and(|m| m.is_file());
            // Windows rejects unlinking an open handle; release it first.
            // If another process grabs the lock in the gap, remove_file fails
            // with a sharing violation instead of deleting the active lock.
            drop(file);
            if removable {
                let _ = std::fs::remove_file(&self.lock_path);
            }
        }
    }
}

impl ProjectLock {
    pub fn is_same(&self, other: &Self) -> bool {
        self.project.is_some() && self.project == other.project
    }

    pub fn acquire(path: &Path, current: &Self) -> Result<Self, PersistenceError> {
        let Some(project) = real_path(path) else {
            return Ok(Self::default());
        };
        if current.held.is_some() && current.project.as_ref() == Some(&project) {
            return Ok(current.clone());
        }
        let held = Self::hold(&project)?;
        Ok(Self {
            project: Some(project),
            held,
        })
    }

    fn hold(project: &Path) -> Result<Option<Arc<Held>>, PersistenceError> {
        let Some(name) = project.file_name() else {
            return Ok(None);
        };
        let lock_path = project.with_file_name(format!(".~lock.{}#", name.to_string_lossy()));
        for _ in 0..10 {
            let Ok(file) = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock_path)
            else {
                return Ok(None);
            };
            match file.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => return Err(PersistenceError::AlreadyOpen),
                Err(TryLockError::Error(_)) => return Ok(None),
            }
            if !is_file_at(&file, &lock_path) {
                continue;
            }
            return Ok(Some(Arc::new(Held {
                lock_path,
                file: Some(file),
            })));
        }
        Ok(None)
    }
}

fn real_path(path: &Path) -> Option<PathBuf> {
    let path = vv_core::resolve_links(path);
    let dir = match path.parent()? {
        dir if dir.as_os_str().is_empty() => Path::new("."),
        dir => dir,
    };
    Some(dir.canonicalize().ok()?.join(path.file_name()?))
}

#[cfg(unix)]
fn is_lock_file(file: &File, path: &Path) -> bool {
    file.metadata().is_ok_and(|m| m.len() == 0)
        && std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
        && is_file_at(file, path)
}

#[cfg(unix)]
fn is_file_at(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

#[cfg(not(unix))]
fn is_file_at(_file: &File, _path: &Path) -> bool {
    true
}

#[cfg(test)]
#[path = "tests/project_lock.rs"]
mod tests;
