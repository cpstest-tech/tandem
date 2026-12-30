use super::*;

#[test]
fn saves_lists_and_prunes_snapshots() {
    let dir = std::env::temp_dir().join(format!("vv-snapshots-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project_path = dir.join("demo.tandem");
    let project = Project::default();
    vv_core::save_project(&project, &project_path).unwrap();

    for i in 0..23 {
        save_snapshot(&project, &project_path, &format!("step {i}")).unwrap();
    }
    let list = list_snapshots(&project_path);
    assert_eq!(list.len(), MAX_SNAPSHOTS);
    assert!(vv_core::load_project(&list[0].path).is_ok());

    let _ = std::fs::remove_dir_all(&dir);
}
