use super::*;
use crate::GradePreset;
use crate::model::*;
use crate::test_support::TempDir;

#[test]
fn save_then_load_round_trips_a_project_with_clips_and_keyframes() {
    let mut project = Project::default();
    let timeline_id = project.timelines.insert(Timeline {
        name: "Timeline 1".into(),
        fps: Rational::new(30, 1),
        resolution: (1920, 1080),
        tracks: vec![Track::new(TrackKind::Video), Track::new(TrackKind::Audio)],
        markers: Vec::new(),
        master: Default::default(),
    });
    let media_id = project.media_pool.insert(MediaItem {
        path: "/tmp/example.mp4".into(),
        meta: MediaMeta {
            duration_frames: 100,
            fps: Rational::new(30, 1),
            width: 1920,
            height: 1080,
            has_video: true,
            has_audio: true,
            sample_rate: 48000,
            channels: 2,
            audio_streams: 1,
            file: Default::default(),
        },
        content_hash: 42,
        compound: None,
        folder: None,
    });

    let clip_id = project.alloc_clip_id();
    let mut effects = EffectStack::default();
    effects.gain_db.upsert(10, -6.0, Interpolation::Linear);
    let mut clip = Clip::from_source_range(
        clip_id,
        ClipSource::Media(media_id),
        0,
        50,
        0,
        Rational::one(),
    );
    clip.effects = effects;
    project.timelines[timeline_id].tracks[0].clips.push(clip);

    let dir = TempDir::new("vv-core-persistence-test");
    let path = dir.join("project.vvproj");

    save_project(&project, &path).expect("save failed");
    let loaded = load_project(&path).expect("load failed");

    assert_eq!(loaded.timelines.len(), 1);
    let loaded_timeline = &loaded.timelines[timeline_id];
    assert_eq!(loaded_timeline.name, "Timeline 1");
    assert_eq!(loaded_timeline.fps, Rational::new(30, 1));
    assert_eq!(loaded_timeline.resolution, (1920, 1080));

    let loaded_clip = &loaded_timeline.tracks[0].clips[0];
    assert_eq!(loaded_clip.id, clip_id);
    assert_eq!(loaded_clip.source_out(), 50);
    assert_eq!(
        loaded_clip.effects.gain_db.keyframe_at(10),
        Some((-6.0, Interpolation::Linear))
    );

    let loaded_media = loaded.media_pool.get(media_id).unwrap();
    assert_eq!(
        loaded_media.path,
        std::path::PathBuf::from("/tmp/example.mp4")
    );
    assert_eq!(loaded_media.meta.sample_rate, 48000);
}

#[test]
fn load_project_from_malformed_ron_returns_an_error() {
    let dir = TempDir::new("vv-core-persistence-test");
    let path = dir.join("broken.vvproj");
    std::fs::write(&path, "this is not valid RON {{{").unwrap();

    assert!(load_project(&path).is_err());
}

#[test]
fn load_project_from_missing_file_returns_an_error() {
    let dir = TempDir::new("vv-core-persistence-test");
    let path = dir.join("does-not-exist.vvproj");
    let _ = std::fs::remove_file(&path);

    assert!(load_project(&path).is_err());
}

#[test]
fn title_params_survive_save_and_load() {
    let title = TitleParams {
        content: crate::Keyframed::constant("Riga 1\nRiga 2".into()),
        anchor: (HAnchor::Left, VAnchor::Bottom),
        case: FontCase::Upper,
        ..Default::default()
    };
    let text = ron::to_string(&title).unwrap();
    let back: TitleParams = ron::from_str(&text).unwrap();
    assert_eq!(back, title);
}

#[test]
fn unknown_clip_colors_load_as_no_color() {
    #[derive(serde::Deserialize)]
    struct Holder {
        #[serde(deserialize_with = "crate::model::lenient_clip_color")]
        color: Option<ClipColor>,
    }
    for (text, expected) in [
        ("(color: Some(Chocolate))", None),
        ("(color: Some(Slate))", Some(ClipColor::Slate)),
        ("(color: None)", None),
    ] {
        let holder: Holder = ron::from_str(text).unwrap();
        assert_eq!(holder.color, expected, "{text}");
    }
}

#[test]
fn filters_saved_without_a_radius_load_with_the_default_one() {
    let filter: ClipFilter = ron::from_str("(kind: Exposure, enabled: true)").unwrap();
    assert_eq!(filter, ClipFilter::new(FilterKind::Exposure));
}

#[test]
fn the_old_grayscale_filter_loads_as_a_black_and_white_color_correction() {
    let filter: ClipFilter = ron::from_str("(kind: Grayscale, enabled: false)").unwrap();
    assert_eq!(filter.kind, FilterKind::ColorCorrection);
    assert!(!filter.enabled);
    assert_eq!(filter.grade.value_at(0), GradePreset::BlackAndWhite.value());
}

#[test]
fn every_filter_kind_survives_save_and_load() {
    use FilterKind::*;
    for kind in [ColorCorrection, BoxBlur, GaussianBlur, Exposure, DropShadow] {
        let filter = ClipFilter::new(kind);
        let text = ron::to_string(&filter).unwrap();
        assert_eq!(
            ron::from_str::<ClipFilter>(&text).unwrap(),
            filter,
            "{kind:?}"
        );
    }
}

#[test]
fn timelines_saved_without_markers_load_with_none() {
    let text = r#"(name: "T", fps: (num: 25, den: 1), resolution: (1920, 1080), tracks: [])"#;
    let timeline: Timeline = ron::from_str(text).unwrap();
    assert!(timeline.markers.is_empty());

    let text = r#"(name: "T", fps: (num: 25, den: 1), resolution: (1920, 1080), tracks: [],
        markers: [(id: (3), start: 12)])"#;
    let timeline: Timeline = ron::from_str(text).unwrap();
    assert_eq!(timeline.markers[0].color, Marker::default_color());
    assert_eq!(timeline.markers[0].duration, 0);
}

#[test]
fn media_folders_survive_save_and_load() {
    let mut project = Project::default();
    let outer = project.folders.insert(MediaFolder {
        name: "Footage".into(),
        parent: None,
    });
    let inner = project.folders.insert(MediaFolder {
        name: "Day 1".into(),
        parent: Some(outer),
    });
    let media = project.media_pool.insert(MediaItem {
        path: "/tmp/a.mp4".into(),
        meta: MediaMeta {
            duration_frames: 10,
            fps: Rational::new(25, 1),
            width: 64,
            height: 48,
            has_video: true,
            has_audio: false,
            sample_rate: 0,
            channels: 0,
            audio_streams: 0,
            file: Default::default(),
        },
        content_hash: 1,
        compound: None,
        folder: Some(inner),
    });
    let dir = TempDir::new("vv-core-folders-test");
    let path = dir.join("project.vvproj");
    save_project(&project, &path).unwrap();
    let loaded = load_project(&path).unwrap();

    assert_eq!(loaded.folders[inner].name, "Day 1");
    assert_eq!(loaded.folders[inner].parent, Some(outer));
    assert_eq!(loaded.media_pool[media].folder, Some(inner));
}

#[test]
fn projects_saved_without_a_precision_load_with_high() {
    let mut project = Project::default();
    project.precision = ProcessingPrecision::Standard;
    let text = ron::to_string(&project).unwrap();
    let old = text.replace(",precision:Standard", "");
    assert_ne!(old, text);
    let project: Project = ron::from_str(&old).unwrap();
    assert_eq!(project.precision, ProcessingPrecision::High);
}

#[test]
fn the_view_round_trips_and_an_older_file_without_it_still_loads() {
    let mut project = Project::default();
    project.view.active_timeline = Some(TimelineId::from_raw(3));
    project.view.playheads.insert(TimelineId::from_raw(3), 1234);

    let dir = TempDir::new("vv-core-persistence-view-test");
    let path = dir.join("project.vvproj");
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().view, project.view);

    let contents = std::fs::read_to_string(&path).unwrap();
    let view = contents
        .find("    view:")
        .expect("the view is the last field");
    std::fs::write(&path, format!("{})", &contents[..view])).unwrap();
    assert_eq!(load_project(&path).unwrap().view, ProjectView::default());
}

#[test]
fn the_old_title_shadow_loads_as_a_drop_shadow_filter() {
    let stack = EffectStack {
        title: Some(TitleParams::default()),
        ..EffectStack::default()
    };
    let color = Rgba {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let old_shadow = |enabled: bool| {
        format!(
            "shadow: (enabled: {enabled}, color: {}, offset: {}, grow: 2.0, blur: 5.0, opacity: 50.0), background:",
            ron::to_string(&color).unwrap(),
            ron::to_string(&[3.0f32, -4.0]).unwrap(),
        )
    };
    let saved = ron::to_string(&stack).unwrap();
    assert!(!saved.contains("shadow:"));

    let loaded: EffectStack =
        ron::from_str(&saved.replacen("background:", &old_shadow(true), 1)).unwrap();
    assert_eq!(loaded.title, Some(TitleParams::default()));
    let expected = ClipFilter {
        radius: Keyframed::constant(5.0),
        amount: Keyframed::constant(50.0),
        offset: [3.0, -4.0].map(Keyframed::constant),
        grow: Keyframed::constant(2.0),
        color,
        ..ClipFilter::new(FilterKind::DropShadow)
    };
    assert_eq!(loaded.filters, std::slice::from_ref(&expected));

    let disabled: EffectStack =
        ron::from_str(&saved.replacen("background:", &old_shadow(false), 1)).unwrap();
    assert!(disabled.filters.is_empty());

    // The OTIO metadata carry the effects as JSON.
    let mut json = serde_json::to_value(&stack).unwrap();
    json["title"]["shadow"] = serde_json::json!({
        "enabled": true, "color": color, "offset": [3.0, -4.0],
        "grow": 2.0, "blur": 5.0, "opacity": 50.0,
    });
    let from_json: EffectStack = serde_json::from_value(json).unwrap();
    assert_eq!(from_json.filters, [expected]);
}

#[test]
fn a_title_saved_with_plain_text_loads_without_text_keyframes() {
    let mut title = TitleParams::default();
    let text = ron::to_string(&title).unwrap();
    let plain = text.replace(&ron::to_string(&title.content).unwrap(), r#""Old text""#);
    assert_ne!(plain, text, "the content was found and replaced");
    let back: TitleParams = ron::from_str(&plain).unwrap();
    assert_eq!(back.content, Keyframed::constant("Old text".to_string()));

    title
        .content
        .upsert(10, "Second".into(), Interpolation::Hold);
    let json = serde_json::to_string(&title).unwrap();
    assert_eq!(serde_json::from_str::<TitleParams>(&json).unwrap(), title);
    let text = ron::to_string(&title).unwrap();
    assert_eq!(ron::from_str::<TitleParams>(&text).unwrap(), title);
}

#[test]
fn a_saved_project_carries_the_current_format_version() {
    let dir = TempDir::new("vv-core-persistence-version-test");
    let path = dir.join("project.vvproj");
    save_project(&Project::default(), &path).unwrap();
    let contents = std::fs::read_to_string(&path).unwrap();
    assert!(contents.contains(&format!("format_version: {CURRENT_FORMAT_VERSION}")));
    assert_eq!(
        load_project(&path).unwrap().format_version(),
        CURRENT_FORMAT_VERSION
    );
}

#[test]
fn a_project_saved_before_versioning_loads_and_is_migrated() {
    let mut project = Project::default();
    project.precision = ProcessingPrecision::Standard;
    let text = ron::to_string(&project).unwrap();
    let old = text.replace(&format!("format_version:{CURRENT_FORMAT_VERSION},"), "");
    assert_ne!(old, text);
    let loaded = project_from_str(&old).unwrap();
    assert_eq!(loaded.format_version(), CURRENT_FORMAT_VERSION);
    assert_eq!(loaded.precision, ProcessingPrecision::Standard);
}

#[test]
fn a_project_from_a_newer_version_is_refused() {
    let text = ron::to_string(&Project::default()).unwrap();
    let newer = CURRENT_FORMAT_VERSION + 1;
    let newer_text = text.replace(
        &format!("format_version:{CURRENT_FORMAT_VERSION}"),
        &format!("format_version:{newer}"),
    );
    assert!(matches!(
        project_from_str(&newer_text),
        Err(PersistenceError::NewerFormat { found, .. }) if found == newer
    ));
}

#[test]
fn saving_replaces_the_file_and_leaves_no_temporary_behind() {
    let dir = TempDir::new("vv-core-persistence-atomic-test");
    let path = dir.join("project.vvproj");
    std::fs::write(&path, "old contents").unwrap();

    save_project(&Project::default(), &path).unwrap();

    assert!(load_project(&path).is_ok());
    let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(".vvproj-save."))
        .collect();
    assert!(leftovers.is_empty(), "leftover temps: {leftovers:?}");
}

#[cfg(unix)]
#[test]
fn saving_refuses_read_only_file_and_follows_symlink() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new("vv-core-persistence-ro-test");
    let target = dir.join("real.vvproj");
    let link = dir.join("link.vvproj");
    save_project(&Project::default(), &target).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    save_project(&Project::default(), &link).unwrap();
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );

    let mut perms = std::fs::metadata(&target).unwrap().permissions();
    perms.set_mode(0o444);
    std::fs::set_permissions(&target, perms).unwrap();
    let err = save_project(&Project::default(), &target);
    let mut restore = std::fs::metadata(&target).unwrap().permissions();
    restore.set_mode(0o644);
    std::fs::set_permissions(&target, restore).unwrap();
    assert!(err.is_err());
}

fn styled_title() -> TitleParams {
    use crate::*;
    let red = Rgba {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let mut gradient = Gradient::two_stops(GradientKind::Radial, red, Rgba::WHITE);
    gradient.offset.upsert(0, 0.0, Interpolation::Linear);
    gradient.offset.upsert(30, 1.0, Interpolation::Linear);
    let mut title = TitleParams::default();
    title.style = TextStyle {
        underlays: vec![TextUnderlay {
            color: red,
            offset: [4.0, -6.0],
            style: TextStyle {
                strokes: vec![TextStroke::default()],
                ..Default::default()
            },
        }],
        sticker: Some(TextSticker {
            asset: "capcut_onfire".into(),
            size: [3.0, 0.5],
            offset: [0.0, 0.5],
            rotation: -4.7,
            start: 0.38,
        }),
        fill: TextFill::Gradient(gradient.clone()),
        strokes: vec![
            TextStroke::default(),
            TextStroke {
                join: StrokeJoin::Miter,
                ..Default::default()
            },
        ],
        shadows: vec![
            TextShadow::default(),
            TextShadow {
                blur: 0.0,
                ..Default::default()
            },
        ],
        glows: vec![TextGlow::default()],
        extrude: Some(TextExtrude::default()),
    };
    title.background = TitleBackground {
        enabled: true,
        shape: BackgroundShape::Pill,
        gradient: Some(gradient),
        padding: 0.5,
        rotation: 8.0,
        ..Default::default()
    };
    title
}

#[test]
fn a_styled_title_survives_save_and_load() {
    let title = styled_title();
    let back: TitleParams = ron::from_str(&ron::to_string(&title).unwrap()).unwrap();
    assert_eq!(back, title);
    let json: TitleParams = serde_json::from_str(&serde_json::to_string(&title).unwrap()).unwrap();
    assert_eq!(json, title);
}

#[test]
fn a_title_saved_before_the_text_style_loads_as_plain_text() {
    let mut json = serde_json::to_value(styled_title()).unwrap();
    let object = json.as_object_mut().unwrap();
    object.remove("style");
    let bg = object["background"].as_object_mut().unwrap();
    for key in ["shape", "gradient", "padding", "rotation"] {
        bg.remove(key);
    }
    let old: TitleParams = serde_json::from_value(json).unwrap();
    assert_eq!(old.style, crate::TextStyle::default());
    assert_eq!(old.background.padding, 0.2);
    assert_eq!(old.background.shape, crate::BackgroundShape::RoundedRect);
    assert!(old.background.gradient.is_none());
}

#[test]
fn a_project_saved_in_format_1_opens_in_the_current_one() {
    let text = ron::to_string(&Project::default()).unwrap();
    let old = text.replace(
        &format!("format_version:{CURRENT_FORMAT_VERSION}"),
        "format_version:1",
    );
    assert_ne!(old, text);
    assert_eq!(
        project_from_str(&old).unwrap().format_version(),
        CURRENT_FORMAT_VERSION
    );
}

#[test]
fn a_format_3_project_finds_its_effect_elements_on_effects_tracks() {
    let mut project = Project::default();
    let mut element = Clip::from_source_range(
        project.alloc_clip_id(),
        ClipSource::Adjustment,
        0,
        75,
        0,
        crate::Rational::one(),
    );
    element.effects.assets = vec![crate::AssetFx::new("noir".to_owned(), vec![1.0])];
    let mut overlay = Track::new(TrackKind::Video);
    overlay.insert_sorted(element);
    let timeline = project.timelines.insert(Timeline {
        name: "T".into(),
        fps: crate::Rational::new(25, 1),
        resolution: (1920, 1080),
        tracks: vec![Track::new_main(), overlay],
        markers: Vec::new(),
        master: Default::default(),
    });
    // Format 3 had no `effects` field.
    let text = ron::to_string(&project)
        .unwrap()
        .replace(
            &format!("format_version:{CURRENT_FORMAT_VERSION}"),
            "format_version:3",
        )
        .replace("effects:true,", "")
        .replace("effects:false,", "");
    assert!(text.contains("format_version:3"));
    let loaded = project_from_str(&text).unwrap();
    let flags: Vec<bool> = loaded.timelines[timeline]
        .tracks
        .iter()
        .map(|t| t.effects)
        .collect();
    assert_eq!(flags, [false, true]);
}

#[test]
fn the_format_version_is_read_from_the_head_of_the_file() {
    assert_eq!(
        head_format_version("(\n    format_version: 4,\n    media_pool: ("),
        Some(4)
    );
    assert_eq!(head_format_version("(format_version:12)"), Some(12));
    assert_eq!(
        head_format_version("(\n    media_pool: (format_version: 3"),
        None
    );
}
