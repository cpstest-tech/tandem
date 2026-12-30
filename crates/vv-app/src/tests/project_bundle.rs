use super::*;

#[test]
fn bundles_external_media_deduplicates_and_skips_missing() {
    let root = std::env::temp_dir().join(format!("vv-bundle-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let src_dir = root.join("src");
    let out_dir = root.join("bundle");
    std::fs::create_dir_all(&src_dir).unwrap();

    let clip_path = src_dir.join("clip.mp4");
    std::fs::write(&clip_path, b"fake video bytes").unwrap();
    let missing_path = src_dir.join("missing.mp4");

    let mut project = Project::default();
    let make_item = |p: PathBuf| vv_core::MediaItem {
        path: p,
        meta: vv_core::MediaMeta {
            duration_frames: 30,
            fps: vv_core::Rational::new(30, 1),
            width: 1920,
            height: 1080,
            has_video: true,
            has_audio: false,
            sample_rate: 48_000,
            channels: 2,
            audio_streams: 0,
            file: Default::default(),
        },
        content_hash: 1,
        compound: None,
        folder: None,
    };
    let id1 = project.media_pool.insert(make_item(clip_path.clone()));
    let id2 = project.media_pool.insert(make_item(clip_path.clone()));
    let id3 = project.media_pool.insert(make_item(missing_path.clone()));

    let report = bundle_project(&project, &out_dir, "My Project").unwrap();
    assert_eq!(report.copied, 1);
    assert_eq!(report.deduplicated, 1);
    assert_eq!(report.skipped_missing, 1);
    assert!(report.project_file.is_file());

    let loaded = vv_core::load_project(&report.project_file).unwrap();
    assert_eq!(loaded.media_pool[id1].path, loaded.media_pool[id2].path);
    assert!(
        loaded.media_pool[id1]
            .path
            .starts_with(out_dir.join("media"))
    );
    assert_eq!(loaded.media_pool[id3].path, missing_path);

    let _ = std::fs::remove_dir_all(&root);
}
