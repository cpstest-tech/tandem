use super::*;

fn effect(kind: AudioEffectKind) -> AudioEffect {
    AudioEffect::new(kind)
}

#[test]
fn a_new_noise_reduction_goes_first_and_the_level_right_after_it() {
    let chain = [
        effect(Cleanup::Noise.default_kind()),
        effect(AudioEffectKind::Mono),
    ];
    assert_eq!(Cleanup::Noise.insert_at(&chain), 0);
    assert_eq!(Cleanup::Level.insert_at(&chain), 1);
    assert_eq!(Cleanup::Level.insert_at(&chain[1..]), 0);
    assert_eq!(Cleanup::Level.insert_at(&chain[..1]), 1);
}

#[test]
fn each_cleanup_finds_only_its_own_effect() {
    let noise = Cleanup::Noise.default_kind();
    let level = Cleanup::Level.default_kind();
    assert!(Cleanup::Noise.matches(&noise) && !Cleanup::Noise.matches(&level));
    assert!(Cleanup::Level.matches(&level) && !Cleanup::Level.matches(&noise));
}

#[test]
fn audio_tracks_includes_video_tracks_with_embedded_audio() {
    use vv_core::Id;
    let mut timeline = Timeline {
        name: "Test".into(),
        fps: vv_core::Rational::new(30, 1),
        resolution: (1920, 1080),
        tracks: Vec::new(),
        markers: Vec::new(),
        master: Default::default(),
    };
    let mut video_track = vv_core::Track::new(TrackKind::Video);
    let mut embedded = vv_core::Clip::from_source_range(
        vv_core::ClipId(1),
        vv_core::ClipSource::SolidColor,
        0,
        30,
        0,
        vv_core::Rational::one(),
    );
    embedded.embedded_audio = true;
    let silent = vv_core::Clip::from_source_range(
        vv_core::ClipId(2),
        vv_core::ClipSource::SolidColor,
        0,
        30,
        30,
        vv_core::Rational::one(),
    );
    video_track.clips = vec![embedded, silent];
    timeline.tracks.push(video_track);

    let tid = TimelineId::from_raw(1);
    let target = |id: u64| PanelTarget {
        timeline: tid,
        track_index: 0,
        clip_id: vv_core::ClipId(id),
        source_frame: 0,
        timeline_start: 0,
        is_solid_color: true,
        is_text: false,
    };
    assert_eq!(audio_tracks(&timeline, &[target(1)]), vec![0]);
    assert!(audio_tracks(&timeline, &[target(2)]).is_empty());
}
