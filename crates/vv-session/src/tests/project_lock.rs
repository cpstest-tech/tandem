use super::*;

fn temp_project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vv-lock-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("project.vvproj")
}

#[test]
fn acquires_rejects_second_holder_and_cleans_up_on_drop() {
    let path = temp_project("basic");
    let first = ProjectLock::acquire(&path, &ProjectLock::default()).unwrap();
    let lock_path = path.with_file_name(".~lock.project.vvproj#");
    assert!(lock_path.exists());
    let err = ProjectLock::acquire(&path, &ProjectLock::default());
    assert!(matches!(err, Err(PersistenceError::AlreadyOpen)));
    // Re-acquiring with the same lock succeeds.
    let same = ProjectLock::acquire(&path, &first).unwrap();
    assert!(first.is_same(&same));
    drop(same);
    assert!(lock_path.exists());
    drop(first);
    assert!(!lock_path.exists());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
