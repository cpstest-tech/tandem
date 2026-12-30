use super::*;
use crate::dispatch::tests::{clip_file, create, error, import, ok, test_dir};
use crate::{ToolCall, dispatch};

/// A session with an empty timeline (V1, A1); returns its id.
fn with_timeline(session: &mut Session) -> String {
    ok(session, ToolCall::CreateTimeline(create("T")))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn solid(session: &mut Session, timeline: &str, at: i64, duration: i64) -> String {
    let result = ok(
        session,
        ToolCall::AddSolidColor(AddSolidColorArgs {
            timeline_id: timeline.into(),
            if_revision: None,
            at,
            duration: Some(duration),
            track: None,
            color: None,
        }),
    );
    result["clips"][0]["id"].as_str().unwrap().to_owned()
}

fn tracks(session: &mut Session, timeline: &str) -> Value {
    ok(
        session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline.into(),
        }),
    )["tracks"]
        .clone()
}

/// `(start, end)` of the clips of a track.
fn spans(session: &mut Session, timeline: &str, track: usize) -> Vec<(i64, i64)> {
    tracks(session, timeline)[track]["clips"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["start"].as_i64().unwrap(), c["end"].as_i64().unwrap()))
        .collect()
}

fn lock(session: &mut Session, timeline: &str, track: &str) {
    ok(
        session,
        ToolCall::SetTrack(SetTrackArgs {
            timeline_id: timeline.into(),
            if_revision: None,
            track: track.into(),
            muted: None,
            solo: None,
            locked: Some(true),
        }),
    );
}

fn insert(timeline: &str, media: &str) -> InsertClipArgs {
    InsertClipArgs {
        timeline_id: timeline.into(),
        if_revision: None,
        media_id: media.into(),
        at: 0,
        source_in: None,
        source_out: None,
        video_track: None,
        audio_track: None,
        video: true,
        audio: true,
    }
}

#[test]
fn speed_changes_linked_media_as_one_undo_step() {
    let dir = test_dir("speed");
    let file = clip_file(&dir, "clip.mp4");
    let mut session = Session::default();
    let media = import(&mut session, &[&file])["media"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let timeline = with_timeline(&mut session);
    let inserted = ok(
        &mut session,
        ToolCall::InsertClip(insert(&timeline, &media)),
    );
    let clip_id = inserted["clips"][0]["id"].as_str().unwrap().to_owned();
    let before = session.history.position();
    let changed = ok(
        &mut session,
        ToolCall::SetClipSpeed(SetClipSpeedArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![clip_id.clone()],
            percent: 200.0,
            pitch_correction: true,
            ripple: true,
        }),
    );
    assert_eq!(session.history.position(), before + 1);
    assert_eq!(changed["clips"].as_array().unwrap().len(), 1);
    assert!(
        changed["clips"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["speed"] == 2.0)
    );
    ok(&mut session, ToolCall::Undo);
    let clip = ok(
        &mut session,
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline,
            clip_id,
        }),
    );
    assert_eq!(clip["speed"], Value::Null);
}

#[test]
fn freeze_frame_is_undoable() {
    let dir = test_dir("freeze");
    let file = clip_file(&dir, "clip.mp4");
    let mut session = Session::default();
    let media = import(&mut session, &[&file])["media"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let timeline = with_timeline(&mut session);
    let inserted = ok(
        &mut session,
        ToolCall::InsertClip(insert(&timeline, &media)),
    );
    let id = inserted["clips"][0]["id"].as_str().unwrap().to_owned();
    ok(
        &mut session,
        ToolCall::FreezeClips(FreezeClipsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![id.clone()],
            frame: Some(5),
        }),
    );
    let clip = || {
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: id.clone(),
        })
    };
    assert!(ok(&mut session, clip())["freeze_frame"].is_number());
    ok(&mut session, ToolCall::Undo);
    assert!(ok(&mut session, clip())["freeze_frame"].is_null());
}

#[test]
fn keyframe_can_be_added_removed_and_undone() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip_id = solid(&mut session, &timeline, 0, 20);
    let clip = || {
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: clip_id.clone(),
        })
    };
    let before = ok(&mut session, clip());
    ok(
        &mut session,
        ToolCall::SetKeyframe(SetKeyframeArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip_id.clone(),
            frame: 5,
            parameter: ScalarKeyframeParam::Opacity,
            value: 40.0,
            interpolation: Some(KeyframeInterpolationArg::EaseInOut),
        }),
    );
    let with_key = ok(&mut session, clip());
    assert_ne!(before["effects"], with_key["effects"]);
    ok(
        &mut session,
        ToolCall::RemoveKeyframe(RemoveKeyframeArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip_id.clone(),
            frame: 5,
            parameter: ScalarKeyframeParam::Opacity,
        }),
    );
    assert_eq!(ok(&mut session, clip())["effects"], before["effects"]);
    ok(&mut session, ToolCall::Undo);
    assert_eq!(ok(&mut session, clip())["effects"], with_key["effects"]);
}

#[test]
fn keyframe_can_be_moved_and_retimed() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip_id = solid(&mut session, &timeline, 0, 20);
    let clip = || {
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: clip_id.clone(),
        })
    };
    ok(
        &mut session,
        ToolCall::SetKeyframe(SetKeyframeArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip_id.clone(),
            frame: 5,
            parameter: ScalarKeyframeParam::Opacity,
            value: 40.0,
            interpolation: None,
        }),
    );
    let placed = ok(&mut session, clip());
    ok(
        &mut session,
        ToolCall::MoveKeyframe(MoveKeyframeArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip_id.clone(),
            frame: 5,
            parameter: ScalarKeyframeParam::Opacity,
            to_frame: 9,
        }),
    );
    let moved = ok(&mut session, clip());
    assert_ne!(placed["effects"], moved["effects"]);
    ok(
        &mut session,
        ToolCall::SetKeyframeInterpolation(SetKeyframeInterpolationArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip_id.clone(),
            frame: 9,
            parameter: ScalarKeyframeParam::Opacity,
            interpolation: KeyframeInterpolationArg::Hold,
        }),
    );
    assert_ne!(ok(&mut session, clip())["effects"], moved["effects"]);
    ok(&mut session, ToolCall::Undo);
    assert_eq!(ok(&mut session, clip())["effects"], moved["effects"]);
    ok(&mut session, ToolCall::Undo);
    assert_eq!(ok(&mut session, clip())["effects"], placed["effects"]);
}

#[test]
fn compound_round_trip_uses_undo_history() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let first = solid(&mut session, &timeline, 0, 10);
    let second = solid(&mut session, &timeline, 10, 10);
    let before = session.history.position();
    let grouped = ok(
        &mut session,
        ToolCall::MakeCompound(ClipsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![first, second],
        }),
    );
    assert_eq!(session.history.position(), before + 1);
    let host = grouped["clips"][0]["id"].as_str().unwrap().to_owned();
    let restored = ok(
        &mut session,
        ToolCall::UngroupCompound(ClipArgs {
            timeline_id: timeline,
            clip_id: host,
        }),
    );
    assert_eq!(restored["clips"].as_array().unwrap().len(), 2);
    assert_eq!(session.history.position(), before + 2);
}

#[test]
fn complete_effects_round_trip_is_undoable() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip_id = solid(&mut session, &timeline, 0, 20);
    let clip = || {
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: clip_id.clone(),
        })
    };
    let before = ok(&mut session, clip());
    let mut effects = before["effects"].clone();
    effects["animations"]["pulse"] = json!(true);
    ok(
        &mut session,
        ToolCall::SetClipEffects(SetClipEffectsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip_id.clone(),
            effects,
        }),
    );
    assert_eq!(
        ok(&mut session, clip())["effects"]["animations"]["pulse"],
        true
    );
    ok(&mut session, ToolCall::Undo);
    assert_eq!(ok(&mut session, clip())["effects"], before["effects"]);
}

#[test]
fn crossing_transition_is_reported_and_undoable() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let left = solid(&mut session, &timeline, 0, 10);
    let right = solid(&mut session, &timeline, 10, 10);
    let transition = serde_json::to_value(Transition {
        kind: TransitionKind::CrossDissolve,
        duration: 8,
        direction: PushDirection::Right,
        ease: Ease::None,
        curve: 0.5,
        asset: None,
    })
    .unwrap();
    ok(
        &mut session,
        ToolCall::SetCrossTransition(SetCrossTransitionArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            left_clip_id: left,
            right_clip_id: right,
            transition: Some(transition),
        }),
    );
    assert_eq!(
        tracks(&mut session, &timeline)[0]["cross_transitions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok(&mut session, ToolCall::Undo);
    assert!(
        tracks(&mut session, &timeline)[0]["cross_transitions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn mixer_gain_and_pan_are_one_undo_step() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let before = session.history.position();
    let result = ok(
        &mut session,
        ToolCall::SetMixer(SetMixerArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            channel: "A1".into(),
            gain_db: Some(-6.0),
            pan: Some(0.25),
        }),
    );
    assert_eq!(session.history.position(), before + 1);
    assert_eq!(result["gain_db"], -6.0);
    assert_eq!(result["pan"], 0.25);
    ok(&mut session, ToolCall::Undo);
    assert_eq!(tracks(&mut session, &timeline)[1]["mixer"]["gain_db"], 0.0);
}

#[test]
fn mixer_effect_chain_is_replaceable_and_undoable() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let effects = serde_json::to_value(vec![vv_core::AudioEffect::new(
        vv_core::AudioEffectKind::Mono,
    )])
    .unwrap();
    ok(
        &mut session,
        ToolCall::SetMixerEffects(SetMixerEffectsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            channel: "A1".into(),
            effects,
        }),
    );
    assert_eq!(
        tracks(&mut session, &timeline)[1]["mixer"]["effects"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    ok(&mut session, ToolCall::Undo);
    assert!(
        tracks(&mut session, &timeline)[1]["mixer"]["effects"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn every_edit_is_one_undo_step_and_a_failed_one_leaves_none() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let before = session.history.position();
    // A generator on a new track: two commands, one step.
    ok(
        &mut session,
        ToolCall::AddTitle(AddTitleArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            text: "Hi".into(),
            at: 0,
            duration: None,
            track: None,
            size: Some(80.0),
            color: Some([1.0, 0.0, 0.0, 1.0]),
            position: None,
        }),
    );
    assert_eq!(session.history.position(), before + 1);

    let bad = ToolCall::Split(SplitArgs {
        timeline_id: timeline.clone(),
        if_revision: None,
        frame: 1000,
        clip_ids: None,
    });
    assert_eq!(
        error(&mut session, bad),
        "no clip of an unlocked track crosses frame 1000"
    );
    assert_eq!(session.history.position(), before + 1);
    ok(&mut session, ToolCall::Undo);
    assert!(spans(&mut session, &timeline, 0).is_empty());
}

#[test]
fn insert_clip_validates_then_links_video_and_audio() {
    let dir = test_dir("insert-clip");
    let a = clip_file(&dir, "a.mp4");
    let mut session = Session::default();
    let media = import(&mut session, &[&a])["media"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let timeline = with_timeline(&mut session);

    let mut args = insert(&timeline, &media);
    args.source_out = Some(1000);
    assert!(error(&mut session, ToolCall::InsertClip(args)).contains("past the end"));
    let mut args = insert(&timeline, &media);
    args.video_track = Some("A1".into());
    assert_eq!(
        error(&mut session, ToolCall::InsertClip(args)),
        "track A1 is not a video track"
    );

    let mut args = insert(&timeline, &media);
    args.at = 10;
    args.source_in = Some(5);
    args.source_out = Some(15);
    let clips = ok(&mut session, ToolCall::InsertClip(args))["clips"].clone();
    let clips = clips.as_array().unwrap();
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0]["track"], "V1");
    assert_eq!(clips[0]["source_in"], 5);
    assert_eq!(clips[0]["source_out"], 15);
}

#[test]
fn insert_clip_audio_only_creates_its_track_when_there_is_none() {
    let dir = test_dir("insert-audio");
    let a = clip_file(&dir, "a.mp4");
    let mut session = Session::default();
    let media = import(&mut session, &[&a])["media"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let timeline = with_timeline(&mut session);
    lock(&mut session, &timeline, "A1");

    let mut args = insert(&timeline, &media);
    args.video = false;
    let clips = ok(&mut session, ToolCall::InsertClip(args))["clips"].clone();
    assert_eq!(clips[0]["track"], "A2");
}

#[test]
fn locked_tracks_refuse_edits() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 50);
    lock(&mut session, &timeline, "V1");
    let delete = ToolCall::DeleteClips(DeleteClipsArgs {
        timeline_id: timeline.clone(),
        if_revision: None,
        clip_ids: vec![clip],
        ripple: false,
    });
    assert_eq!(error(&mut session, delete), "track V1 is locked");
    let title = ToolCall::AddTitle(AddTitleArgs {
        timeline_id: timeline.clone(),
        if_revision: None,
        text: "x".into(),
        at: 0,
        duration: None,
        track: Some("V1".into()),
        size: None,
        color: None,
        position: None,
    });
    assert_eq!(error(&mut session, title), "track V1 is locked");
}

#[test]
fn split_reports_both_halves() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 50);

    let result = ok(
        &mut session,
        ToolCall::Split(SplitArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            frame: 20,
            clip_ids: Some(vec![clip.clone()]),
        }),
    );

    assert_eq!(result["split"][0]["left"], json!(clip));
    assert_eq!(result["split"][0]["track"], "V1");
    assert_eq!(spans(&mut session, &timeline, 0), [(0, 20), (20, 50)]);
}

#[test]
fn delete_ranges_rejects_tracks_with_ripple_and_lifts_on_named_tracks() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    solid(&mut session, &timeline, 0, 100);
    ok(
        &mut session,
        ToolCall::AddTrack(AddTrackArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            kind: TrackKindArg::Video,
        }),
    );
    let ranges = |ripple, tracks: Option<Vec<String>>| {
        ToolCall::DeleteRanges(DeleteRangesArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            ranges: vec![[10, 20]],
            ripple,
            tracks,
            media_id: None,
        })
    };
    assert!(error(&mut session, ranges(true, Some(vec!["V1".into()]))).contains("ripple"));
    assert_eq!(
        error(
            &mut session,
            ToolCall::DeleteRanges(DeleteRangesArgs {
                timeline_id: timeline.clone(),
                if_revision: None,
                ranges: vec![[20, 10]],
                ripple: false,
                tracks: None,
                media_id: None,
            })
        ),
        "invalid range [20, 10)"
    );

    ok(&mut session, ranges(false, Some(vec!["V2".into()])));
    assert_eq!(spans(&mut session, &timeline, 0), [(0, 100)]);
    ok(&mut session, ranges(true, None));
    assert_eq!(spans(&mut session, &timeline, 0), [(0, 10), (10, 90)]);
    // Named after the tool, not after the split it starts with.
    assert_eq!(ok(&mut session, ToolCall::Undo)["undone"], "RippleDelete");
}

#[test]
fn move_and_trim_validate_their_targets() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let a = solid(&mut session, &timeline, 0, 50);
    let b = solid(&mut session, &timeline, 50, 50);

    let wrong_kind = ToolCall::MoveClips(MoveClipsArgs {
        timeline_id: timeline.clone(),
        if_revision: None,
        moves: vec![ClipMove {
            clip_id: a.clone(),
            start: 0,
            track: Some("A1".into()),
        }],
    });
    assert_eq!(
        error(&mut session, wrong_kind),
        "track A1 is not a video track"
    );
    // Moving `a` over `b` overwrites the start of `b`.
    ok(
        &mut session,
        ToolCall::MoveClips(MoveClipsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            moves: vec![ClipMove {
                clip_id: a.clone(),
                start: 30,
                track: None,
            }],
        }),
    );
    assert_eq!(spans(&mut session, &timeline, 0), [(30, 80), (80, 100)]);

    let trim = |clip: &str, edge, frame| {
        ToolCall::TrimClip(TrimClipArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip.into(),
            edge,
            frame,
        })
    };
    assert_eq!(
        error(&mut session, trim(&b, EdgeArg::Start, 100)),
        "the start edge can go from frame 0 to frame 99"
    );
    ok(&mut session, trim(&b, EdgeArg::End, 120));
    assert_eq!(spans(&mut session, &timeline, 0), [(30, 80), (80, 120)]);
}

#[test]
fn set_clip_properties_checks_ranges_and_applies_everything() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 50);
    let props = |opacity, fade_in| SetClipPropertiesArgs {
        timeline_id: timeline.clone(),
        if_revision: None,
        clip_ids: vec![clip.clone()],
        opacity,
        position: Some([10.0, -5.0]),
        scale: None,
        rotation: None,
        gain_db: None,
        disabled: Some(true),
        fade_in,
        fade_out: None,
        fill_color: Some([0.0, 0.0, 1.0, 1.0]),
        matte: Some(MatteArg::Luma),
    };
    assert_eq!(
        error(
            &mut session,
            ToolCall::SetClipProperties(props(Some(150.0), None))
        ),
        "opacity goes from 0 to 100"
    );
    assert!(
        error(
            &mut session,
            ToolCall::SetClipProperties(props(None, Some(60)))
        )
        .starts_with("fade_in of clip")
    );

    let before = session.history.position();
    ok(
        &mut session,
        ToolCall::SetClipProperties(props(Some(40.0), Some(10))),
    );
    assert_eq!(session.history.position(), before + 1);
    let detail = ok(
        &mut session,
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: clip.clone(),
        }),
    );
    assert_eq!(detail["disabled"], true);
    assert_eq!(detail["fade_in"], 10);
    assert_eq!(detail["effects"]["color"]["default"]["b"], 1.0);
    assert_eq!(detail["effects"]["matte"], "Luma");
}

#[test]
fn links_and_markers() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let a = solid(&mut session, &timeline, 0, 50);
    let b = solid(&mut session, &timeline, 50, 50);
    let clips = ToolCall::LinkClips(ClipsArgs {
        timeline_id: timeline.clone(),
        if_revision: None,
        clip_ids: vec![a.clone(), b.clone()],
    });
    let linked = ok(&mut session, clips);
    assert!(!linked["clips"][0]["link_group"].is_null());
    let unlink = || {
        ToolCall::UnlinkClips(ClipsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![a.clone()],
        })
    };
    let unlinked = ok(&mut session, unlink());
    assert!(unlinked["clips"][0]["link_group"].is_null());
    assert_eq!(
        error(&mut session, unlink()),
        "none of these clips is linked"
    );

    let marker = ok(
        &mut session,
        ToolCall::AddMarker(AddMarkerArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            at: 12,
            duration: None,
            note: Some("check".into()),
            color: None,
        }),
    )["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut edited = ok(
        &mut session,
        ToolCall::EditMarker(EditMarkerArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            marker_id: marker.clone(),
            at: Some(20),
            duration: Some(5),
            note: None,
            color: None,
        }),
    );
    assert!(edited["revision"].is_string());
    edited.as_object_mut().unwrap().remove("revision");
    assert_eq!(
        edited,
        json!({ "id": marker, "start": 20, "duration": 5, "note": "check", "color": "yellow" })
    );
    ok(
        &mut session,
        ToolCall::DeleteMarker(MarkerArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            marker_id: marker.clone(),
        }),
    );
    let markers = ok(
        &mut session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    )["markers"]
        .clone();
    assert_eq!(markers, json!([]));
}

#[test]
fn unknown_ids_are_reported() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let call = ToolCall::GetClip(ClipArgs {
        timeline_id: timeline.clone(),
        clip_id: "99".into(),
    });
    assert_eq!(error(&mut session, call), "no clip \"99\" in this timeline");
    let call = ToolCall::GetTimeline(TimelineArgs {
        timeline_id: "7".into(),
    });
    assert_eq!(error(&mut session, call), "unknown timeline id \"7\"");
    assert!(matches!(
        dispatch(&mut Session::default(), ToolCall::Undo),
        crate::Dispatch::Handled(Err(_))
    ));
}

#[test]
fn clip_colors_are_set_read_and_cleared() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let a = solid(&mut session, &timeline, 0, 50);
    let b = solid(&mut session, &timeline, 50, 50);
    let color = |clip_ids: Vec<String>, color| {
        ToolCall::SetClipColor(SetClipColorArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids,
            color,
        })
    };

    let result = ok(
        &mut session,
        color(vec![a.clone(), b.clone()], ClipColorArg::Purple),
    );
    assert_eq!(result["clips"][0]["clip_color"], "purple");
    assert_eq!(
        tracks(&mut session, &timeline)[0]["clips"][1]["clip_color"],
        "purple"
    );
    assert_eq!(
        ok(&mut session, ToolCall::Undo)["undone"],
        "ClipDisplayColor"
    );
    ok(&mut session, ToolCall::Redo);

    ok(&mut session, color(vec![a.clone()], ClipColorArg::None));
    let clip = ok(
        &mut session,
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: a,
        }),
    );
    assert!(clip["clip_color"].is_null(), "back to the default color");

    lock(&mut session, &timeline, "V1");
    assert_eq!(
        error(&mut session, color(vec![b], ClipColorArg::Red)),
        "track V1 is locked"
    );
}

#[test]
fn markers_carry_a_color_and_are_listed() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let add = |at, color| {
        ToolCall::AddMarker(AddMarkerArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            at,
            duration: None,
            note: None,
            color,
        })
    };
    let first = ok(&mut session, add(10, None));
    assert_eq!(first["color"], "yellow", "the UI's default");
    ok(&mut session, add(40, Some(PaletteColor::Cyan)));
    ok(
        &mut session,
        ToolCall::EditMarker(EditMarkerArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            marker_id: first["id"].as_str().unwrap().into(),
            at: None,
            duration: None,
            note: Some("retake".into()),
            color: Some(PaletteColor::Red),
        }),
    );

    let markers = ok(
        &mut session,
        ToolCall::GetMarkers(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    )["markers"]
        .clone();

    let summary: Vec<(i64, &str, &str)> = markers
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["start"].as_i64().unwrap(),
                m["color"].as_str().unwrap(),
                m["note"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(summary, [(10, "red", "retake"), (40, "cyan", "")]);
}

#[test]
fn edits_are_refused_when_the_timeline_changed_since_the_agent_read_it() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let other = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 50);
    let read = ok(
        &mut session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    )["revision"]
        .as_str()
        .unwrap()
        .to_owned();
    let split_at = |frame, if_revision: &str| {
        ToolCall::Split(SplitArgs {
            timeline_id: timeline.clone(),
            if_revision: Some(if_revision.to_owned()),
            frame,
            clip_ids: None,
        })
    };

    // Edits elsewhere do not count.
    solid(&mut session, &other, 0, 50);
    let result = ok(&mut session, split_at(20, &read));
    let after_split = result["revision"].as_str().unwrap().to_owned();
    assert_ne!(after_split, read);

    // The user edits this timeline: the agent's stale revision is refused.
    ok(
        &mut session,
        ToolCall::SetClipColor(SetClipColorArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![clip],
            color: ClipColorArg::Red,
        }),
    );
    let refused = error(&mut session, split_at(10, &after_split));
    assert!(
        refused.starts_with("the timeline changed since you read it"),
        "{refused}"
    );
    assert_eq!(spans(&mut session, &timeline, 0), [(0, 20), (20, 50)]);
}

#[test]
fn delete_ranges_by_media_frames_finds_the_material_after_earlier_cuts() {
    let dir = test_dir("media-ranges");
    let a = clip_file(&dir, "a.mp4");
    let mut session = Session::default();
    let media = import(&mut session, &[&a])["media"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // At the media's fps, so media and timeline frames match one to one.
    let mut args = create("T");
    args.from_media = Some(media.clone());
    let timeline = ok(&mut session, ToolCall::CreateTimeline(args))["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut session,
        ToolCall::InsertClip(insert(&timeline, &media)),
    );
    let delete = |ranges: Vec<[i64; 2]>, media_id: Option<String>| {
        ToolCall::DeleteRanges(DeleteRangesArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            ranges,
            ripple: true,
            tracks: None,
            media_id,
        })
    };
    ok(&mut session, delete(vec![[0, 10]], None));

    let result = ok(&mut session, delete(vec![[15, 20]], Some(media.clone())));

    let removed: Vec<(String, i64, i64)> = result["removed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["track"].as_str().unwrap().to_owned(),
                r["start"].as_i64().unwrap(),
                r["end"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(removed, [("V1".into(), 5, 10)]);
    let not_there = error(&mut session, delete(vec![[0, 5]], Some(media)));
    assert!(not_there.starts_with("none of those frames"), "{not_there}");
}

fn transition(timeline: &str, clip: &str, edge: EdgeArg) -> SetTransitionArgs {
    SetTransitionArgs {
        timeline_id: timeline.into(),
        if_revision: None,
        clip_ids: vec![clip.into()],
        edge,
        kind: None,
        duration: None,
        direction: None,
        ease: None,
        curve: None,
    }
}

fn clip_effects(session: &mut Session, timeline: &str, clip: &str) -> Value {
    ok(
        session,
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.into(),
            clip_id: clip.into(),
        }),
    )["effects"]
        .clone()
}

#[test]
fn transitions_get_defaults_keep_earlier_values_and_are_removed() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 100);

    let result = ok(
        &mut session,
        ToolCall::SetTransition(transition(&timeline, &clip, EdgeArg::Start)),
    );
    assert_eq!(result["clips"][0]["effects"], json!(["transition_in"]));
    let push = &clip_effects(&mut session, &timeline, &clip)["transition_in"];
    assert_eq!(push["kind"], "Push");
    // 0.45 s at the default 25 fps.
    assert_eq!(push["duration"], 11);
    assert_eq!(push["direction"], "Right");
    assert_eq!(push["ease"], "InOut");
    assert_eq!(ok(&mut session, ToolCall::Undo)["undone"], "Transition");
    ok(&mut session, ToolCall::Redo);

    let mut args = transition(&timeline, &clip, EdgeArg::Start);
    args.direction = Some(DirectionArg::Up);
    ok(&mut session, ToolCall::SetTransition(args));
    let push = &clip_effects(&mut session, &timeline, &clip)["transition_in"];
    assert_eq!(push["direction"], "Up");
    assert_eq!(push["duration"], 11);

    let mut args = transition(&timeline, &clip, EdgeArg::Start);
    args.kind = Some(TransitionKindArg::None);
    ok(&mut session, ToolCall::SetTransition(args));
    assert!(clip_effects(&mut session, &timeline, &clip)["transition_in"].is_null());
}

#[test]
fn transitions_longer_than_the_clip_are_cut_with_a_warning() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 20);
    let mut args = transition(&timeline, &clip, EdgeArg::End);
    args.duration = Some(50);
    let result = ok(&mut session, ToolCall::SetTransition(args));
    assert_eq!(result["warnings"].as_array().unwrap().len(), 1);
    assert_eq!(
        clip_effects(&mut session, &timeline, &clip)["transition_out"]["duration"],
        20
    );

    let mut args = transition(&timeline, &clip, EdgeArg::End);
    args.curve = Some(2.0);
    assert_eq!(
        error(&mut session, ToolCall::SetTransition(args)),
        "`curve` must be between 0 and 1"
    );
}

fn mask(shape: MaskShapeArg) -> MaskArg {
    MaskArg {
        shape,
        invert: false,
        mode: None,
        center: None,
        size: None,
        rotation: None,
        roundness: None,
        feather: None,
        expansion: None,
        opacity: None,
        points: None,
    }
}

#[test]
fn masks_are_set_reported_and_validated() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let clip = solid(&mut session, &timeline, 0, 50);
    let set = |masks| {
        ToolCall::SetClipMasks(SetClipMasksArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_id: clip.clone(),
            masks,
        })
    };

    let result = ok(
        &mut session,
        set(vec![
            MaskArg {
                center: Some([100.0, -50.0]),
                size: Some([300.0, 200.0]),
                feather: Some(20.0),
                invert: true,
                ..mask(MaskShapeArg::Ellipse)
            },
            MaskArg {
                mode: Some(MaskModeArg::Subtract),
                points: Some(vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]]),
                ..mask(MaskShapeArg::Path)
            },
        ]),
    );
    assert!(
        result["clips"][0]["effects"]
            .as_array()
            .unwrap()
            .contains(&json!("masks"))
    );
    let masks = &clip_effects(&mut session, &timeline, &clip)["masks"];
    assert_eq!(masks[0]["shape"], "Ellipse");
    assert_eq!(masks[0]["invert"], true);
    assert_eq!(masks[1]["mode"], "Subtract");
    assert_eq!(
        masks[1]["path"]["default"]["points"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(ok(&mut session, ToolCall::Undo)["undone"], "Masks");
    ok(&mut session, ToolCall::Redo);

    assert!(error(&mut session, set(vec![mask(MaskShapeArg::Path)])).contains("points"));
    assert!(
        error(
            &mut session,
            set(vec![MaskArg {
                opacity: Some(150.0),
                ..mask(MaskShapeArg::Rectangle)
            }])
        )
        .contains("opacity")
    );
    ok(&mut session, set(Vec::new()));
    assert_eq!(
        clip_effects(&mut session, &timeline, &clip)["masks"],
        json!([])
    );
}

#[test]
fn generate_captions_and_apply_subtitle_template_use_native_templates() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let generated = ok(
        &mut session,
        ToolCall::GenerateCaptions(GenerateCaptionsArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            template_id: Some("word_pop".into()),
            track: Some("V1".into()),
            language: Some("it".into()),
            words: Some(vec![
                CaptionWordArg {
                    text: "ciao".into(),
                    start_ms: 0,
                    end_ms: 400,
                },
                CaptionWordArg {
                    text: "mondo".into(),
                    start_ms: 420,
                    end_ms: 900,
                },
            ]),
            media_id: None,
            stream: None,
            range: None,
            force_transcribe: false,
            linked: true,
        }),
    );
    assert_eq!(generated["template_id"], "word_pop");
    assert_eq!(generated["language"], "it");
    assert_eq!(generated["track"], "V1");
    assert_eq!(generated["clip_count"], 2);
    let first_id = generated["clips"][0]["id"].as_str().unwrap().to_owned();
    let fx = clip_effects(&mut session, &timeline, &first_id);
    assert_eq!(fx["title"]["font_family"], "ZY Resolve");
    assert_eq!(fx["title"]["case"], "Upper");
    assert_eq!(fx["title"]["anim"]["enter"]["id"], "sub_pop");
    assert_eq!(fx["filters"][0]["kind"], "DropShadow");

    let switched = ok(
        &mut session,
        ToolCall::ApplySubtitleTemplate(ApplySubtitleTemplateArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            template_id: "line_classic".into(),
            track: None,
            language: None,
            words: None,
            linked: true,
        }),
    );
    assert_eq!(switched["template_id"], "line_classic");
    assert_eq!(switched["language"], "it");
    assert_eq!(switched["clip_count"], 1);
    let line_id = switched["clips"][0]["id"].as_str().unwrap().to_owned();
    let line_fx = clip_effects(&mut session, &timeline, &line_id);
    assert_eq!(line_fx["title"]["font_family"], "Montserrat");
    assert_eq!(line_fx["title"]["background"]["enabled"], true);

    assert!(
        error(
            &mut session,
            ToolCall::ApplySubtitleTemplate(ApplySubtitleTemplateArgs {
                timeline_id: timeline.clone(),
                if_revision: None,
                template_id: "nonexistent".into(),
                track: None,
                language: None,
                words: None,
                linked: true,
            })
        )
        .contains("word_pop")
    );
}

#[test]
fn apply_filter_and_set_title_style_update_clips_ergonomically() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let added = ok(
        &mut session,
        ToolCall::AddTitle(AddTitleArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            text: "Hello".into(),
            at: 0,
            duration: Some(30),
            track: None,
            size: None,
            color: None,
            position: None,
        }),
    );
    let clip = added["clips"][0]["id"].as_str().unwrap().to_owned();

    // Non-media clips keep consistent source_in / source_out.
    let tl = ok(
        &mut session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    );
    let tl_clip = &tl["tracks"][0]["clips"][0];
    let detail = ok(
        &mut session,
        ToolCall::GetClip(ClipArgs {
            timeline_id: timeline.clone(),
            clip_id: clip.clone(),
        }),
    );
    assert_eq!(tl_clip["source_in"], 0);
    assert_eq!(tl_clip["source_out"], 30);
    assert_eq!(detail["source_in"], tl_clip["source_in"]);
    assert_eq!(detail["source_out"], tl_clip["source_out"]);

    let filtered = ok(
        &mut session,
        ToolCall::ApplyFilter(ApplyFilterArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            asset_id: "filters/vivid".into(),
            intensity: Some(0.8),
            params: None,
            enabled: Some(true),
            remove: false,
            replace: false,
        }),
    );
    assert_eq!(filtered["asset_id"], "filters/vivid");
    let fx = clip_effects(&mut session, &timeline, &clip);
    assert_eq!(fx["assets"][0]["id"], "filters/vivid");
    assert!((fx["assets"][0]["params"][0].as_f64().unwrap() - 0.8).abs() < 1e-5);

    ok(
        &mut session,
        ToolCall::SetTitleStyle(SetTitleStyleArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            text: Some("Boom".into()),
            font_family: Some("Montserrat".into()),
            font_weight: Some(800),
            italic: Some(false),
            size: Some(72.0),
            color: Some([1.0, 0.9, 0.1, 1.0]),
            case: Some(FontCaseArg::Upper),
            align: Some(TextAlignArg::Center),
            position: Some([0.0, -100.0]),
            tracking: Some(10.0),
            line_spacing: Some(4.0),
            stroke: Some(TitleStrokeArg {
                enabled: Some(true),
                color: Some([0.0, 0.0, 0.0, 1.0]),
                width: Some(5.0),
                join: Some(StrokeJoinArg::Round),
            }),
            shadow: Some(TitleShadowArg {
                enabled: Some(true),
                color: Some([0.0, 0.0, 0.0, 1.0]),
                offset: Some([0.0, 0.0]),
                blur: Some(4.0),
                opacity: Some(90.0),
                grow: Some(2.0),
                as_filter: true,
            }),
            background: Some(TitleBackgroundArg {
                enabled: Some(true),
                color: Some([0.0, 0.0, 0.0, 1.0]),
                opacity: Some(60.0),
                corner_radius: Some(0.2),
                padding: Some(0.3),
                outline_color: None,
                outline_width: None,
                width: None,
                height: None,
                shape: Some(BackgroundShapeArg::Pill),
                rotation: None,
            }),
            anim_enter: Some("sub_pop".into()),
            anim_enter_duration: Some(0.25),
            anim_exit: None,
            anim_loop: None,
        }),
    );
    let styled = clip_effects(&mut session, &timeline, &clip);
    assert_eq!(styled["title"]["content"]["default"], "Boom");
    assert_eq!(styled["title"]["font_family"], "Montserrat");
    assert_eq!(styled["title"]["font_weight"], 800);
    assert_eq!(styled["title"]["case"], "Upper");
    assert_eq!(styled["title"]["style"]["strokes"][0]["width"], 5.0);
    assert_eq!(styled["title"]["background"]["shape"], "Pill");
    assert_eq!(styled["title"]["anim"]["enter"]["id"], "sub_pop");
    assert_eq!(styled["title"]["anim"]["enter"]["duration"], 0.25);
    assert_eq!(styled["filters"][0]["kind"], "DropShadow");

    ok(
        &mut session,
        ToolCall::ApplyFilter(ApplyFilterArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            clip_ids: vec![clip.clone()],
            asset_id: "filters/vivid".into(),
            intensity: None,
            params: None,
            enabled: None,
            remove: true,
            replace: false,
        }),
    );
    assert_eq!(
        clip_effects(&mut session, &timeline, &clip)["assets"],
        json!([])
    );
}

#[test]
fn batch_edit_runs_atomically_in_one_undo_step() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let res = ok(
        &mut session,
        ToolCall::BatchEdit(BatchEditArgs {
            timeline_id: Some(timeline.clone()),
            if_revision: None,
            ops: vec![
                BatchOp {
                    tool: "add_title".into(),
                    args: json!({ "text": "One", "at": 0, "duration": 20 }),
                },
                BatchOp {
                    tool: "add_title".into(),
                    args: json!({ "text": "Two", "at": 20, "duration": 20 }),
                },
            ],
            stop_on_error: true,
            atomic: true,
        }),
    );
    assert_eq!(res["succeeded"], 2);
    assert_eq!(res["failed"], 0);
    let tl = ok(
        &mut session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    );
    assert_eq!(tl["tracks"][0]["clips"].as_array().unwrap().len(), 2);

    // One undo reverts both titles.
    ok(&mut session, ToolCall::Undo);
    let tl = ok(
        &mut session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    );
    assert_eq!(tl["tracks"][0]["clips"].as_array().unwrap().len(), 0);

    // Failing op rolls back the batch when atomic.
    let err = error(
        &mut session,
        ToolCall::BatchEdit(BatchEditArgs {
            timeline_id: Some(timeline.clone()),
            if_revision: None,
            ops: vec![
                BatchOp {
                    tool: "add_title".into(),
                    args: json!({ "text": "Keep?", "at": 0, "duration": 20 }),
                },
                BatchOp {
                    tool: "unknown_tool".into(),
                    args: json!({}),
                },
            ],
            stop_on_error: true,
            atomic: true,
        }),
    );
    assert!(err.contains("rolled back"));
    let tl = ok(
        &mut session,
        ToolCall::GetTimeline(TimelineArgs {
            timeline_id: timeline,
        }),
    );
    assert_eq!(tl["tracks"][0]["clips"].as_array().unwrap().len(), 0);
}

#[test]
fn wave2_batch_refs_color_canvas_captions_srt_and_pool_work() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);

    // batch_edit with `$0.clips[0].id` cross-reference
    let batched = ok(
        &mut session,
        ToolCall::BatchEdit(BatchEditArgs {
            timeline_id: Some(timeline.clone()),
            if_revision: None,
            ops: vec![
                BatchOp {
                    tool: "add_title".into(),
                    args: json!({ "text": "RefTest", "at": 10, "duration": 20 }),
                },
                BatchOp {
                    tool: "set_color_grade".into(),
                    args: json!({ "clip_ids": ["$0.clips[0].id"], "contrast": 1.2, "saturation": 1.3 }),
                },
                BatchOp {
                    tool: "set_clip_canvas".into(),
                    args: json!({ "clip_ids": ["$0.clips[0].id"], "mode": "blur", "radius": 32.0 }),
                },
                BatchOp {
                    tool: "set_clip_blend_mode".into(),
                    args: json!({ "clip_ids": ["$0.clips[0].id"], "blend_mode": "screen" }),
                },
                BatchOp {
                    tool: "close_all_gaps".into(),
                    args: json!({}),
                },
            ],
            stop_on_error: true,
            atomic: true,
        }),
    );
    assert_eq!(batched["succeeded"], 5);
    assert_eq!(batched["failed"], 0);
    let clip_id = batched["results"][0]["result"]["clips"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let fx = clip_effects(&mut session, &timeline, &clip_id);
    assert_eq!(fx["filters"][0]["kind"], "ColorCorrection");
    assert_eq!(fx["canvas"]["Blur"]["radius"], 32.0);
    assert_eq!(fx["blend_mode"], "Screen");

    // Discovery tools
    let templates = ok(&mut session, ToolCall::ListSubtitleTemplates);
    assert_eq!(templates["templates"].as_array().unwrap().len(), 21);
    let anims = ok(&mut session, ToolCall::ListTextAnimPresets);
    assert!(anims["subtitle_in"].as_array().unwrap().len() >= 6);

    // Import SRT -> inspect -> edit line -> export SRT
    ok(
        &mut session,
        ToolCall::ImportSrt(ImportSrtArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            srt: Some("1\n00:00:00,000 --> 00:00:01,000\nHello world\n\n".into()),
            path: None,
            template_id: Some("line_classic".into()),
            track: None,
            language: Some("en".into()),
            linked: true,
        }),
    );
    let caps = ok(
        &mut session,
        ToolCall::GetCaptions(TimelineArgs {
            timeline_id: timeline.clone(),
        }),
    );
    assert_eq!(caps["has_captions"], true);
    assert!(caps["srt"].as_str().unwrap().contains("Hello world"));

    ok(
        &mut session,
        ToolCall::EditCaptionLine(EditCaptionLineArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            action: CaptionEditAction::SetText,
            line_index: Some(0),
            text: Some("Ciao mondo".into()),
            start_ms: None,
            end_ms: None,
            linked: None,
            template_id: None,
            track: None,
        }),
    );
    let exported = ok(
        &mut session,
        ToolCall::ExportSrt(ExportSrtArgs {
            timeline_id: timeline.clone(),
            path: None,
            format: Some("srt".into()),
        }),
    );
    assert!(exported["content"].as_str().unwrap().contains("Ciao mondo"));

    // Pool folder CRUD
    let folder = ok(
        &mut session,
        ToolCall::CreateFolder(CreateFolderArgs {
            name: "B-Roll".into(),
            parent: None,
        }),
    );
    let folder_id = folder["id"].as_str().unwrap().to_owned();
    ok(
        &mut session,
        ToolCall::RenameFolder(RenameFolderArgs {
            folder_id: folder_id.clone(),
            name: "Footage".into(),
        }),
    );
    ok(
        &mut session,
        ToolCall::DeleteFolder(FolderArgs { folder_id }),
    );

    // Beat markers + mixer audio effect
    let beats = ok(
        &mut session,
        ToolCall::SetBeatMarkers(SetBeatMarkersArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            beats: vec![0, 15, 30],
            note: None,
            color: None,
            replace: true,
        }),
    );
    assert_eq!(beats["added_count"], 3);
    let fx_res = ok(
        &mut session,
        ToolCall::AddAudioEffect(AddAudioEffectArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            channel: "A1".into(),
            kind: AudioEffectKindArg::Mono,
            enabled: Some(true),
            target_db: None,
            normalize_mode: None,
        }),
    );
    assert_eq!(fx_res["effects"].as_array().unwrap().len(), 1);
    ok(
        &mut session,
        ToolCall::RemoveAudioEffect(RemoveAudioEffectArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            channel: "A1".into(),
            index: 0,
        }),
    );
    assert!(
        ok(&mut session, ToolCall::GetHistory)["total"]
            .as_u64()
            .unwrap()
            > 0
    );
}

#[test]
fn enhance_voice_applies_chain_and_undoes() {
    let mut session = Session::default();
    let timeline = with_timeline(&mut session);
    let result = ok(
        &mut session,
        ToolCall::EnhanceVoice(EnhanceVoiceArgs {
            timeline_id: timeline.clone(),
            track: None,
            preset: Some("podcast".into()),
            if_revision: None,
        }),
    );
    assert_eq!(result["preset"], "podcast");
    assert_eq!(result["target_lufs"], -16.0);
    assert_eq!(result["effects_applied"], 4);
    ok(&mut session, ToolCall::Undo);
    let msg = error(
        &mut session,
        ToolCall::EnhanceVoice(EnhanceVoiceArgs {
            timeline_id: timeline,
            track: None,
            preset: Some("invalid".into()),
            if_revision: None,
        }),
    );
    assert!(msg.contains("unknown voice preset"));
}
