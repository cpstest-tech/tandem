//! The tools that change a timeline. Each one validates everything first,
//! then applies as a single undo step (`one_step`).

use std::collections::{BTreeSet, HashSet};

use serde_json::{Value, json};
use vv_core::edit::{self, ClipRef, Generator, MediaInsert, RangeDelete, TargetTracks};
use vv_core::{
    ClipColor, ClipSource, CommandLabel, Ease, FadeEdge, FrameIdx, LinkClips, Marker, Project,
    PushDirection, Rgba, SetClipColor, SetClipFade, SetClipsDisabled, SetClipsDisplayColor,
    SetMarker, SetTrackFlag, TimelineId, TrackFlag, TrackKind, TransformParam, Transition,
    TransitionKind, TrimEdge, UnlinkClip,
};
use vv_session::Session;

use crate::ids;
use crate::json::{clip_json, marker_json, timeline_json, track_name};
use crate::tools::*;

type Result<T> = std::result::Result<T, ToolError>;

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(ToolError(message.into()))
}

/// `apply` runs as one undo step, named `label` (or after its first
/// command). It should not fail once it started changing things; if it
/// does, what it applied is undone.
pub(crate) fn one_step(
    session: &mut Session,
    timeline: TimelineId,
    label: Option<CommandLabel>,
    apply: impl FnOnce(&mut Session) -> Result<Value>,
) -> ToolResult {
    let before = session.history.position();
    let mark = session.history.begin_group();
    let result = apply(session);
    match label {
        Some(label) => session.history.end_group_as(mark, label),
        None => session.history.end_group(mark),
    }
    match result {
        Ok(mut value) => {
            session.sync_timeline_media(timeline);
            // Lets the agent chain edits without reading the timeline again.
            if let Some(object) = value.as_object_mut() {
                object.insert(
                    "revision".into(),
                    json!(session.timeline_revision(timeline)),
                );
            }
            Ok(ToolOutput::json(value))
        }
        Err(e) => {
            if session.history.position() > before {
                session.history.undo(&mut session.project);
            }
            Err(e)
        }
    }
}

pub(crate) fn ensure_unlocked(
    project: &Project,
    timeline: TimelineId,
    track_index: usize,
) -> Result<()> {
    if project.timelines[timeline].tracks[track_index].locked {
        return fail(format!(
            "track {} is locked",
            track_name(project, timeline, track_index)
        ));
    }
    Ok(())
}

pub(crate) fn ensure_kind(
    project: &Project,
    timeline: TimelineId,
    track_index: usize,
    kind: TrackKind,
) -> Result<()> {
    if project.timelines[timeline].tracks[track_index].kind != kind {
        return fail(format!(
            "track {} is not a {} track",
            track_name(project, timeline, track_index),
            match kind {
                TrackKind::Video => "video",
                TrackKind::Audio => "audio",
            }
        ));
    }
    Ok(())
}

pub(crate) fn clips_json(project: &Project, timeline: TimelineId, refs: &[ClipRef]) -> Vec<Value> {
    refs.iter()
        .filter_map(|&(track, id)| {
            // A clip may have changed track, e.g. after a move.
            let track = if project.timelines[timeline].clip(track, id).is_some() {
                track
            } else {
                ids::clip_ref(project, timeline, &id.0.to_string()).ok()?.0
            };
            let clip = project.timelines[timeline].clip(track, id)?;
            Some(clip_json(project, timeline, track, clip))
        })
        .collect()
}

pub(crate) fn rgba([r, g, b, a]: [f32; 4]) -> Result<Rgba> {
    if [r, g, b, a].iter().any(|c| !(0.0..=1.0).contains(c)) {
        return fail("color components go from 0 to 1");
    }
    Ok(Rgba { r, g, b, a })
}

pub(crate) fn add_track(session: &mut Session, args: AddTrackArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let kind = match args.kind {
        TrackKindArg::Video => TrackKind::Video,
        TrackKindArg::Audio => TrackKind::Audio,
    };
    one_step(session, timeline, Some(CommandLabel::AddTrack), |s| {
        let index = edit::add_track(&mut s.project, &mut s.history, timeline, kind);
        Ok(json!({ "track": track_name(&s.project, timeline, index) }))
    })
}

pub(crate) fn set_track(session: &mut Session, args: SetTrackArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let index = ids::track_index(&session.project, timeline, &args.track)?;
    one_step(session, timeline, None, |s| {
        for (flag, value) in [
            (TrackFlag::Muted, args.muted),
            (TrackFlag::Solo, args.solo),
            (TrackFlag::Locked, args.locked),
        ] {
            if let Some(value) = value {
                s.history.do_command(
                    &mut s.project,
                    Box::new(SetTrackFlag::new(timeline, index, flag, value)),
                );
            }
        }
        let track = &s.project.timelines[timeline].tracks[index];
        Ok(json!({
            "track": track_name(&s.project, timeline, index),
            "muted": track.muted,
            "solo": track.solo,
            "locked": track.locked,
        }))
    })
}

pub(crate) fn set_mixer(session: &mut Session, args: SetMixerArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = if args.channel == "master" {
        vv_core::MixerChannel::Master
    } else {
        let track = ids::track_index(project, timeline, &args.channel)?;
        ensure_kind(project, timeline, track, TrackKind::Audio)?;
        ensure_unlocked(project, timeline, track)?;
        vv_core::MixerChannel::Track(track)
    };
    if args.gain_db.is_none() && args.pan.is_none() {
        return fail("pass gain_db or pan");
    }
    for (param, value) in [
        (vv_core::MixerParam::GainDb, args.gain_db),
        (vv_core::MixerParam::Pan, args.pan),
    ] {
        if let Some(value) = value
            && (!value.is_finite() || !param.range().contains(&value))
        {
            return fail(format!(
                "{param:?} must be from {} to {}",
                param.range().start(),
                param.range().end()
            ));
        }
    }
    one_step(session, timeline, None, |s| {
        for (param, value) in [
            (vv_core::MixerParam::GainDb, args.gain_db),
            (vv_core::MixerParam::Pan, args.pan),
        ] {
            if let Some(value) = value {
                s.history.do_command(
                    &mut s.project,
                    Box::new(vv_core::SetMixerParam::new(timeline, channel, param, value)),
                );
            }
        }
        let strip = match channel {
            vv_core::MixerChannel::Track(track) => &s.project.timelines[timeline].tracks[track].mix,
            vv_core::MixerChannel::Master => &s.project.timelines[timeline].master,
        };
        Ok(json!({ "gain_db": strip.gain_db, "pan": strip.pan }))
    })
}

pub(crate) fn set_mixer_effects(session: &mut Session, args: SetMixerEffectsArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = if args.channel == "master" {
        vv_core::MixerChannel::Master
    } else {
        let track = ids::track_index(project, timeline, &args.channel)?;
        ensure_kind(project, timeline, track, TrackKind::Audio)?;
        ensure_unlocked(project, timeline, track)?;
        vv_core::MixerChannel::Track(track)
    };
    let effects: Vec<vv_core::AudioEffect> = serde_json::from_value(args.effects)
        .map_err(|e| ToolError(format!("invalid mixer effects array: {e}")))?;
    let old_count = match channel {
        vv_core::MixerChannel::Track(track) => {
            project.timelines[timeline].tracks[track].mix.effects.len()
        }
        vv_core::MixerChannel::Master => project.timelines[timeline].master.effects.len(),
    };
    one_step(session, timeline, None, |s| {
        for index in (0..old_count).rev() {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::RemoveAudioEffect::new(timeline, channel, index)),
            );
        }
        for effect in effects {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::AddAudioEffect::new(timeline, channel, effect)),
            );
        }
        let strip = match channel {
            vv_core::MixerChannel::Track(track) => &s.project.timelines[timeline].tracks[track].mix,
            vv_core::MixerChannel::Master => &s.project.timelines[timeline].master,
        };
        Ok(json!({ "effects": strip.effects }))
    })
}

pub(crate) fn insert_clip(session: &mut Session, args: InsertClipArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let media_id = ids::media_id(project, &args.media_id)?;
    if project.would_create_a_cycle(media_id, timeline) {
        return fail("that timeline contains this one: inserting it would nest it in itself");
    }
    let meta = &project.media_pool[media_id].meta;
    let default_out = if meta.is_image() {
        (meta.fps.as_f64() * 5.0).round() as FrameIdx
    } else {
        meta.duration_frames
    };
    let source_in = args.source_in.unwrap_or(0);
    let source_out = args.source_out.unwrap_or(default_out);
    if source_in < 0 || source_in >= source_out {
        return fail(format!("empty source range {source_in}..{source_out}"));
    }
    if !meta.is_image() && source_out > meta.duration_frames {
        return fail(format!(
            "source_out {source_out} is past the end of the media ({} frames)",
            meta.duration_frames
        ));
    }
    if args.at < 0 {
        return fail("`at` must not be negative");
    }
    let video = args.video && meta.has_video;
    let audio = args.audio && meta.has_audio;
    if !video && !audio {
        return fail("nothing to insert: no video or audio selected from this media");
    }
    let video_track = match (&args.video_track, video) {
        (Some(name), true) => {
            let index = ids::track_index(project, timeline, name)?;
            ensure_kind(project, timeline, index, TrackKind::Video)?;
            ensure_unlocked(project, timeline, index)?;
            Some(index)
        }
        _ => None,
    };
    let audio_track = match (&args.audio_track, audio) {
        (Some(name), true) => {
            let index = ids::track_index(project, timeline, name)?;
            ensure_kind(project, timeline, index, TrackKind::Audio)?;
            ensure_unlocked(project, timeline, index)?;
            Some(index)
        }
        _ => None,
    };
    one_step(session, timeline, Some(CommandLabel::InsertClips), |s| {
        let tl = &s.project.timelines[timeline];
        let video_track = match (
            video,
            video_track,
            tl.first_unlocked_track_index(TrackKind::Video),
        ) {
            (false, _, _) => None,
            (true, Some(index), _) | (true, None, Some(index)) => Some(index),
            (true, None, None) => Some(edit::add_track(
                &mut s.project,
                &mut s.history,
                timeline,
                TrackKind::Video,
            )),
        };
        // `insert_media` drops a video's audio without audio tracks.
        let has_audio_track = s.project.timelines[timeline]
            .first_unlocked_track_index(TrackKind::Audio)
            .is_some();
        let extra_audio = match (audio, audio_track, has_audio_track) {
            (true, Some(index), _) => Some(index),
            (true, None, false) => Some(edit::add_track(
                &mut s.project,
                &mut s.history,
                timeline,
                TrackKind::Audio,
            )),
            _ => None,
        };
        let refs = edit::insert_media(
            &mut s.project,
            &mut s.history,
            timeline,
            MediaInsert {
                media_id,
                source_in,
                source_out,
                video,
                audio,
            },
            args.at,
            TargetTracks {
                video: video_track,
                extra_audio,
            },
        )
        .unwrap_or_default();
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn split(session: &mut Session, args: SplitArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let only: Option<BTreeSet<ClipRef>> = match &args.clip_ids {
        Some(clip_ids) => Some(
            ids::clip_refs(&session.project, timeline, clip_ids)?
                .into_iter()
                .collect(),
        ),
        None => None,
    };
    one_step(session, timeline, Some(CommandLabel::SplitClips), |s| {
        let pieces = edit::split_clips(
            &mut s.project,
            &mut s.history,
            timeline,
            args.frame,
            only.as_ref(),
        );
        if pieces.is_empty() {
            return fail(format!(
                "no clip of an unlocked track crosses frame {}",
                args.frame
            ));
        }
        let pieces: Vec<Value> = pieces
            .iter()
            .map(|&((track, left), right)| {
                json!({
                    "track": track_name(&s.project, timeline, track),
                    "left": left.0.to_string(),
                    "right": right.0.to_string(),
                })
            })
            .collect();
        Ok(json!({ "split": pieces }))
    })
}

pub(crate) fn delete_clips(session: &mut Session, args: DeleteClipsArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
    }
    one_step(
        session,
        timeline,
        Some(if args.ripple {
            CommandLabel::RippleDelete
        } else {
            CommandLabel::DeleteClips
        }),
        |s| {
            if args.ripple {
                edit::ripple_delete_clips(&mut s.project, &mut s.history, timeline, &refs);
            } else {
                edit::delete_clips(&mut s.project, &mut s.history, timeline, &refs);
            }
            Ok(json!({ "timeline": timeline_json(s, timeline) }))
        },
    )
}

pub(crate) fn delete_ranges(session: &mut Session, args: DeleteRangesArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if args.ranges.is_empty() {
        return fail("no ranges given");
    }
    if let Some([start, end]) = args.ranges.iter().find(|[s, e]| *s < 0 || e <= s) {
        return fail(format!("invalid range [{start}, {end})"));
    }
    let mode = match (args.ripple, &args.tracks) {
        (true, Some(_)) => {
            return fail(
                "`tracks` only applies without `ripple`: rippling shifts every unlocked track",
            );
        }
        (true, None) => RangeDelete::Ripple,
        (false, None) => RangeDelete::Lift { tracks: None },
        (false, Some(names)) => {
            let mut tracks = Vec::new();
            for name in names {
                let index = ids::track_index(project, timeline, name)?;
                ensure_unlocked(project, timeline, index)?;
                tracks.push(index);
            }
            RangeDelete::Lift {
                tracks: Some(tracks),
            }
        }
    };
    let ranges: Vec<(FrameIdx, FrameIdx)> = args.ranges.iter().map(|&[s, e]| (s, e)).collect();
    let media = match &args.media_id {
        Some(id) => {
            let media = ids::media_id(project, id)?;
            let tracks = match &mode {
                RangeDelete::Lift { tracks } => tracks.as_deref(),
                RangeDelete::Ripple => None,
            };
            if edit::media_ranges_on_timeline(project, timeline, media, &ranges, tracks).is_empty()
            {
                return fail(
                    "none of those frames of the media are on this timeline (on unlocked tracks)",
                );
            }
            Some(media)
        }
        None => None,
    };
    one_step(
        session,
        timeline,
        Some(if args.ripple {
            CommandLabel::RippleDelete
        } else {
            CommandLabel::DeleteClips
        }),
        |s| {
            let removed = match media {
                Some(media) => edit::delete_media_ranges(
                    &mut s.project,
                    &mut s.history,
                    timeline,
                    media,
                    &ranges,
                    &mode,
                ),
                None => {
                    edit::delete_ranges(&mut s.project, &mut s.history, timeline, &ranges, &mode);
                    Vec::new()
                }
            };
            let mut value = json!({ "timeline": timeline_json(s, timeline) });
            if media.is_some() {
                value["removed"] = removed
                    .iter()
                    .map(|&(track, start, end)| {
                        json!({
                            "track": track_name(&s.project, timeline, track),
                            "start": start,
                            "end": end,
                        })
                    })
                    .collect();
            }
            Ok(value)
        },
    )
}

pub(crate) fn move_clips(session: &mut Session, args: MoveClipsArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if args.moves.is_empty() {
        return fail("no moves given");
    }
    let mut seen = HashSet::new();
    let mut moves = Vec::new();
    for m in &args.moves {
        let (from, clip_id) = ids::clip_ref(project, timeline, &m.clip_id)?;
        if !seen.insert(clip_id) {
            return fail(format!("clip {} is moved twice", m.clip_id));
        }
        let to = match &m.track {
            Some(name) => ids::track_index(project, timeline, name)?,
            None => from,
        };
        ensure_kind(
            project,
            timeline,
            to,
            project.timelines[timeline].tracks[from].kind,
        )?;
        ensure_unlocked(project, timeline, from)?;
        ensure_unlocked(project, timeline, to)?;
        if m.start < 0 {
            return fail("a clip cannot start before frame 0");
        }
        moves.push((clip_id, from, to, m.start));
    }
    let refs: Vec<ClipRef> = moves.iter().map(|&(id, _, to, _)| (to, id)).collect();
    one_step(session, timeline, Some(CommandLabel::MoveClips), |s| {
        edit::move_clips(&mut s.project, &mut s.history, timeline, moves);
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn trim_clip(session: &mut Session, args: TrimClipArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let clip_ref = ids::clip_ref(project, timeline, &args.clip_id)?;
    ensure_unlocked(project, timeline, clip_ref.0)?;
    let edge = match args.edge {
        EdgeArg::Start => TrimEdge::Start,
        EdgeArg::End => TrimEdge::End,
    };
    let clip = project.timelines[timeline]
        .clip(clip_ref.0, clip_ref.1)
        .expect("found above");
    let (min, max) = edit::trim_range(project, clip, edge);
    if !(min..=max).contains(&args.frame) {
        return fail(format!(
            "the {} edge can go from frame {min} to {}",
            match edge {
                TrimEdge::Start => "start",
                TrimEdge::End => "end",
            },
            if max == FrameIdx::MAX {
                "any later frame".to_string()
            } else {
                format!("frame {max}")
            }
        ));
    }
    one_step(session, timeline, Some(CommandLabel::TrimClips), |s| {
        edit::trim_clip(
            &mut s.project,
            &mut s.history,
            timeline,
            clip_ref,
            edge,
            args.frame,
        );
        Ok(json!({ "clips": clips_json(&s.project, timeline, &[clip_ref]) }))
    })
}

pub(crate) fn set_clip_speed(session: &mut Session, args: SetClipSpeedArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if !args.percent.is_finite() || !(1.0..=10_000.0).contains(&args.percent) {
        return fail("speed percent must be from 1 to 10000");
    }
    if args.clip_ids.is_empty() {
        return fail("clip_ids must not be empty");
    }
    let refs = ids::clip_refs(project, timeline, &args.clip_ids)?;
    let tl = &project.timelines[timeline];
    let mut targets: BTreeSet<ClipRef> = refs.iter().copied().collect();
    for &(track, id) in &refs {
        targets.extend(tl.linked_members(track, id));
    }
    let refs: Vec<_> = targets.into_iter().collect();
    for &(track, id) in &refs {
        ensure_unlocked(project, timeline, track)?;
        let clip = project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        if !matches!(clip.source, ClipSource::Media(_)) {
            return fail(format!("clip {} is not a media clip", id.0));
        }
    }
    one_step(session, timeline, Some(CommandLabel::ClipSpeed), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::SetClipSpeed::new(
                timeline,
                refs.clone(),
                vv_core::Rational::from_percent(args.percent),
                args.pitch_correction,
                if args.ripple {
                    vv_core::SpeedFit::Ripple
                } else {
                    vv_core::SpeedFit::KeepLength
                },
            )),
        );
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn freeze_clips(session: &mut Session, args: FreezeClipsArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if args.clip_ids.is_empty() {
        return fail("clip_ids must not be empty");
    }
    if args.frame.is_some_and(|frame| frame < 0) {
        return fail("frame must not be negative");
    }
    let refs = ids::clip_refs(project, timeline, &args.clip_ids)?;
    for &(track, id) in &refs {
        ensure_unlocked(project, timeline, track)?;
        ensure_kind(project, timeline, track, TrackKind::Video)?;
        let clip = project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        if !matches!(clip.source, ClipSource::Media(_)) {
            return fail(format!("clip {} is not a media clip", id.0));
        }
    }
    one_step(session, timeline, Some(CommandLabel::FreezeFrame), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::SetClipFreeze::new(
                timeline,
                refs.clone(),
                args.frame,
            )),
        );
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

fn keyframe_target(param: ScalarKeyframeParam) -> vv_core::KeyframeTarget {
    use ScalarKeyframeParam as P;
    let transform = match param {
        P::ZoomX => TransformParam::ZoomX,
        P::ZoomY => TransformParam::ZoomY,
        P::PositionX => TransformParam::PositionX,
        P::PositionY => TransformParam::PositionY,
        P::Rotation => TransformParam::Rotation,
        P::AnchorX => TransformParam::AnchorX,
        P::AnchorY => TransformParam::AnchorY,
        P::CropLeft => TransformParam::CropLeft,
        P::CropTop => TransformParam::CropTop,
        P::CropRight => TransformParam::CropRight,
        P::CropBottom => TransformParam::CropBottom,
        P::CropSoftness => TransformParam::CropSoftness,
        P::Opacity => TransformParam::Opacity,
        P::GainDb => return vv_core::KeyframeTarget::Gain,
    };
    vv_core::KeyframeTarget::TransformParam(transform)
}

fn interpolation_of(arg: KeyframeInterpolationArg) -> vv_core::Interpolation {
    match arg {
        KeyframeInterpolationArg::Hold => vv_core::Interpolation::Hold,
        KeyframeInterpolationArg::Linear => vv_core::Interpolation::Linear,
        KeyframeInterpolationArg::EaseInOut => vv_core::Interpolation::EaseInOut,
        KeyframeInterpolationArg::EaseIn => vv_core::Interpolation::EaseIn,
        KeyframeInterpolationArg::EaseOut => vv_core::Interpolation::EaseOut,
    }
}

fn keyframe_clip(
    session: &Session,
    timeline_id: &str,
    revision: Option<&str>,
    clip_id: &str,
    frame: i64,
) -> Result<(TimelineId, ClipRef)> {
    let project = &session.project;
    let timeline = ids::timeline_id(project, timeline_id)?;
    ids::check_revision(session, timeline, revision)?;
    let clip_ref = ids::clip_ref(project, timeline, clip_id)?;
    ensure_unlocked(project, timeline, clip_ref.0)?;
    let clip = project.timelines[timeline]
        .clip(clip_ref.0, clip_ref.1)
        .expect("found above");
    if !(clip.source_in()..clip.source_out()).contains(&frame) {
        return fail(format!(
            "frame must be from {} to {}",
            clip.source_in(),
            clip.source_out() - 1
        ));
    }
    Ok((timeline, clip_ref))
}

pub(crate) fn set_keyframe(session: &mut Session, args: SetKeyframeArgs) -> ToolResult {
    let (timeline, (track, id)) = keyframe_clip(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        &args.clip_id,
        args.frame,
    )?;
    if !args.value.is_finite() {
        return fail("keyframe value must be finite");
    }
    let target = keyframe_target(args.parameter);
    let value = match target {
        vv_core::KeyframeTarget::TransformParam(param) => {
            vv_core::KeyframeValue::TransformParam(param, args.value)
        }
        vv_core::KeyframeTarget::Gain => vv_core::KeyframeValue::Gain(args.value),
        _ => unreachable!(),
    };
    let interpolation = interpolation_of(
        args.interpolation
            .unwrap_or(KeyframeInterpolationArg::Linear),
    );
    one_step(session, timeline, Some(CommandLabel::SetKeyframe), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::UpsertKeyframe::new(
                timeline,
                track,
                id,
                args.frame,
                value,
                interpolation,
            )),
        );
        let clip = s.project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        Ok(json!({ "clip": clip_json(&s.project, timeline, track, clip) }))
    })
}

pub(crate) fn remove_keyframe(session: &mut Session, args: RemoveKeyframeArgs) -> ToolResult {
    let (timeline, (track, id)) = keyframe_clip(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        &args.clip_id,
        args.frame,
    )?;
    let target = keyframe_target(args.parameter);
    one_step(session, timeline, Some(CommandLabel::RemoveKeyframe), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::RemoveKeyframe::new(
                timeline, track, id, target, args.frame,
            )),
        );
        let clip = s.project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        Ok(json!({ "clip": clip_json(&s.project, timeline, track, clip) }))
    })
}

pub(crate) fn move_keyframe(session: &mut Session, args: MoveKeyframeArgs) -> ToolResult {
    let (timeline, (track, id)) = keyframe_clip(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        &args.clip_id,
        args.frame,
    )?;
    keyframe_clip(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        &args.clip_id,
        args.to_frame,
    )?;
    let target = keyframe_target(args.parameter);
    one_step(session, timeline, Some(CommandLabel::MoveKeyframes), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::MoveKeyframes::new(
                timeline,
                track,
                id,
                vec![(target, args.frame)],
                args.to_frame - args.frame,
            )),
        );
        let clip = s.project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        Ok(json!({ "clip": clip_json(&s.project, timeline, track, clip) }))
    })
}

pub(crate) fn set_keyframe_interpolation(
    session: &mut Session,
    args: SetKeyframeInterpolationArgs,
) -> ToolResult {
    let (timeline, (track, id)) = keyframe_clip(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        &args.clip_id,
        args.frame,
    )?;
    let target = keyframe_target(args.parameter);
    let interpolation = interpolation_of(args.interpolation);
    one_step(
        session,
        timeline,
        Some(CommandLabel::SetInterpolation),
        |s| {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::SetKeyframeInterpolation::new(
                    timeline,
                    track,
                    id,
                    vec![(target, args.frame)],
                    interpolation,
                )),
            );
            let clip = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above");
            Ok(json!({ "clip": clip_json(&s.project, timeline, track, clip) }))
        },
    )
}

pub(crate) fn make_compound(session: &mut Session, args: ClipsArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if args.clip_ids.is_empty() {
        return fail("clip_ids must not be empty");
    }
    let refs = ids::clip_refs(project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_unlocked(project, timeline, track)?;
    }
    let plan = vv_core::plan_compound_clip(project, timeline, &refs)
        .ok_or_else(|| ToolError("no clips to group".into()))?;
    one_step(
        session,
        timeline,
        Some(CommandLabel::MakeCompoundClip),
        |s| {
            let (media, commands) =
                vv_core::compound_clip_commands(&mut s.project, timeline, &refs, &plan);
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::CompositeCommand::new(
                    CommandLabel::MakeCompoundClip,
                    commands,
                )),
            );
            let tl = &s.project.timelines[timeline];
            let mut clips = Vec::new();
            for (track, t) in tl.tracks.iter().enumerate() {
                for clip in &t.clips {
                    if matches!(clip.source, ClipSource::Media(id) if id == media) {
                        clips.push(clip_json(&s.project, timeline, track, clip));
                    }
                }
            }
            Ok(json!({ "media_id": ids::key_to_string(media), "clips": clips }))
        },
    )
}

pub(crate) fn ungroup_compound(session: &mut Session, args: ClipArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    let (track, id) = ids::clip_ref(project, timeline, &args.clip_id)?;
    ensure_unlocked(project, timeline, track)?;
    for (linked_track, _) in project.timelines[timeline].linked_members(track, id) {
        ensure_unlocked(project, timeline, linked_track)?;
    }
    let refs = vv_core::fx::ungroup_compound_clip(
        &mut session.project,
        &mut session.history,
        timeline,
        track,
        id,
    )
    .map_err(|e| ToolError(format!("cannot ungroup compound clip: {e:?}")))?;
    session.sync_timeline_media(timeline);
    Ok(ToolOutput::json(json!({
        "clips": clips_json(&session.project, timeline, &refs),
        "revision": session.timeline_revision(timeline),
    })))
}

pub(crate) fn set_clip_effects(session: &mut Session, args: SetClipEffectsArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, id) = ids::clip_ref(project, timeline, &args.clip_id)?;
    ensure_unlocked(project, timeline, track)?;
    let effects: vv_core::EffectStack = serde_json::from_value(args.effects)
        .map_err(|e| ToolError(format!("invalid effects object: {e}")))?;
    let clip = project.timelines[timeline]
        .clip(track, id)
        .expect("found above");
    if effects.title.is_some() && !matches!(clip.source, ClipSource::Text) {
        return fail("title effects require a text clip");
    }
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::SetClipValue::new(
                timeline,
                track,
                id,
                CommandLabel::ApplyPreset,
                effects,
                |clip| &mut clip.effects,
            )),
        );
        let clip = s.project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        Ok(json!({ "clip": crate::json::clip_detail_json(&s.project, timeline, track, clip) }))
    })
}

pub(crate) fn set_cross_transition(
    session: &mut Session,
    args: SetCrossTransitionArgs,
) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, left_id) = ids::clip_ref(project, timeline, &args.left_clip_id)?;
    let (right_track, right_id) = ids::clip_ref(project, timeline, &args.right_clip_id)?;
    if track != right_track {
        return fail("crossing clips must be on the same track");
    }
    ensure_unlocked(project, timeline, track)?;
    ensure_kind(project, timeline, track, TrackKind::Video)?;
    let tl_track = &project.timelines[timeline].tracks[track];
    let left = tl_track.clip(left_id).expect("found above");
    let right = tl_track.clip(right_id).expect("found above");
    if left.timeline_end() != right.timeline_start || left.is_adjustment() || right.is_adjustment()
    {
        return fail("crossing clips must be adjacent video clips, not adjustments");
    }
    let value = args
        .transition
        .map(|value| {
            serde_json::from_value::<Transition>(value)
                .map_err(|e| ToolError(format!("invalid transition object: {e}")))
        })
        .transpose()?;
    if let Some(transition) = &value {
        let max = vv_core::CrossTransition::max_duration(left, right);
        if !(1..=max).contains(&transition.duration) {
            return fail(format!("transition duration must be from 1 to {max}"));
        }
        if !transition.curve.is_finite() || !(0.0..=1.0).contains(&transition.curve) {
            return fail("transition curve must be from 0 to 1");
        }
    }
    let crossing = value.map(|transition| vv_core::CrossTransition {
        left_clip: left_id,
        right_clip: right_id,
        transition,
    });
    one_step(session, timeline, Some(CommandLabel::Transition), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::SetCrossTransition::new(
                timeline, track, left_id, crossing,
            )),
        );
        Ok(json!({ "left_clip_id": args.left_clip_id, "right_clip_id": args.right_clip_id }))
    })
}

pub(crate) fn set_clip_properties(
    session: &mut Session,
    args: SetClipPropertiesArgs,
) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(project, timeline, &args.clip_ids)?;
    let tl = &project.timelines[timeline];
    for &(track, id) in &refs {
        ensure_unlocked(project, timeline, track)?;
        let clip = tl.clip(track, id).expect("found above");
        for (fade, name) in [(args.fade_in, "fade_in"), (args.fade_out, "fade_out")] {
            if fade.is_some_and(|f| !(0..=clip.timeline_len).contains(&f)) {
                return fail(format!(
                    "{name} of clip {} must be 0 to its length, {}",
                    id.0, clip.timeline_len
                ));
            }
        }
        if args.fill_color.is_some() && !matches!(clip.source, ClipSource::SolidColor) {
            return fail(format!("clip {} is not a solid color clip", id.0));
        }
    }
    if args.opacity.is_some_and(|o| !(0.0..=100.0).contains(&o)) {
        return fail("opacity goes from 0 to 100");
    }
    let color = args.fill_color.map(rgba).transpose()?;
    let mut params = Vec::new();
    if let Some(o) = args.opacity {
        params.push((TransformParam::Opacity, o));
    }
    if let Some([x, y]) = args.position {
        params.extend([
            (TransformParam::PositionX, x),
            (TransformParam::PositionY, y),
        ]);
    }
    if let Some([x, y]) = args.scale {
        params.extend([(TransformParam::ZoomX, x), (TransformParam::ZoomY, y)]);
    }
    if let Some(r) = args.rotation {
        params.push((TransformParam::Rotation, r));
    }
    let mut warnings = Vec::new();
    for &(track, id) in &refs {
        let clip = tl.clip(track, id).expect("found above");
        for &(param, _) in &params {
            if !clip.effects.transform.track(param).is_constant() {
                warnings.push(format!(
                    "clip {}: {param:?} has keyframes, which override the value set",
                    id.0
                ));
            }
        }
        if args.gain_db.is_some() && !clip.effects.gain_db.is_constant() {
            warnings.push(format!(
                "clip {}: gain has keyframes, which override the value set",
                id.0
            ));
        }
    }
    one_step(session, timeline, None, |s| {
        let do_command = |s: &mut Session, cmd: Box<dyn vv_core::Command>| {
            s.history.do_command(&mut s.project, cmd)
        };
        for &(track, id) in &refs {
            for &(param, value) in &params {
                do_command(
                    s,
                    Box::new(vv_core::set_clip_transform_param(
                        timeline, track, id, param, value,
                    )),
                );
            }
            if let Some(gain) = args.gain_db {
                do_command(
                    s,
                    Box::new(vv_core::set_clip_gain(timeline, track, id, gain)),
                );
            }
            for (fade, edge) in [(args.fade_in, FadeEdge::In), (args.fade_out, FadeEdge::Out)] {
                if let Some(fade) = fade {
                    do_command(
                        s,
                        Box::new(SetClipFade::new(timeline, track, id, edge, fade)),
                    );
                }
            }
            if let Some(color) = color {
                do_command(s, Box::new(SetClipColor::new(timeline, track, id, color)));
            }
            if let Some(matte) = args.matte {
                do_command(
                    s,
                    Box::new(vv_core::set_clip_matte(timeline, track, id, matte.mode())),
                );
            }
        }
        if let Some(disabled) = args.disabled {
            do_command(
                s,
                Box::new(SetClipsDisabled::new(timeline, refs.clone(), disabled)),
            );
        }
        Ok(json!({
            "clips": clips_json(&s.project, timeline, &refs),
            "warnings": warnings,
        }))
    })
}

/// Video track for a new generator clip: the named one, else the first
/// unlocked one (created if needed, inside the undo step).
fn generator_track(
    project: &Project,
    timeline: TimelineId,
    name: Option<&str>,
) -> Result<Option<usize>> {
    let Some(name) = name else {
        return Ok(None);
    };
    let index = ids::track_index(project, timeline, name)?;
    ensure_kind(project, timeline, index, TrackKind::Video)?;
    ensure_unlocked(project, timeline, index)?;
    Ok(Some(index))
}

fn add_generator(
    session: &mut Session,
    timeline_id: &str,
    if_revision: Option<&str>,
    generator: Generator,
    at: FrameIdx,
    duration: Option<FrameIdx>,
    track: Option<&str>,
    customize: impl FnOnce(&mut Session, TimelineId, ClipRef),
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, timeline_id)?;
    ids::check_revision(session, timeline, if_revision)?;
    if at < 0 {
        return fail("`at` must not be negative");
    }
    if duration.is_some_and(|d| d <= 0) {
        return fail("the duration must be at least one frame");
    }
    let track = generator_track(&session.project, timeline, track)?;
    one_step(session, timeline, Some(CommandLabel::InsertClips), |s| {
        let track = match track
            .or_else(|| s.project.timelines[timeline].first_unlocked_track_index(TrackKind::Video))
        {
            Some(index) => index,
            None => edit::add_track(&mut s.project, &mut s.history, timeline, TrackKind::Video),
        };
        let id = edit::insert_generator(
            &mut s.project,
            &mut s.history,
            timeline,
            generator,
            track,
            at,
            duration,
        );
        customize(s, timeline, (track, id));
        Ok(json!({ "clips": clips_json(&s.project, timeline, &[(track, id)]) }))
    })
}

pub(crate) fn add_title(session: &mut Session, args: AddTitleArgs) -> ToolResult {
    let color = args.color.map(rgba).transpose()?;
    if args.size.is_some_and(|size| size <= 0.0) {
        return fail("the size must be positive");
    }
    add_generator(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        Generator::Text,
        args.at,
        args.duration,
        args.track.as_deref(),
        |s, timeline, (track, id)| {
            let clip = s.project.timelines[timeline]
                .clip(track, id)
                .expect("just inserted");
            let mut title = clip.effects.title.clone().unwrap_or_default();
            title.content = vv_core::Keyframed::constant(args.text);
            if let Some(size) = args.size {
                title.size = size;
            }
            if let Some(color) = color {
                title.color = color;
            }
            if let Some(position) = args.position {
                title.position = position;
            }
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::set_clip_title(timeline, track, id, title)),
            );
        },
    )
}

pub(crate) fn add_solid_color(session: &mut Session, args: AddSolidColorArgs) -> ToolResult {
    let color = args.color.map(rgba).transpose()?;
    add_generator(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        Generator::SolidColor,
        args.at,
        args.duration,
        args.track.as_deref(),
        |s, timeline, (track, id)| {
            if let Some(color) = color {
                s.history.do_command(
                    &mut s.project,
                    Box::new(SetClipColor::new(timeline, track, id, color)),
                );
            }
        },
    )
}

pub(crate) fn add_adjustment_clip(
    session: &mut Session,
    args: AddAdjustmentClipArgs,
) -> ToolResult {
    add_generator(
        session,
        &args.timeline_id,
        args.if_revision.as_deref(),
        Generator::Adjustment,
        args.at,
        args.duration,
        args.track.as_deref(),
        |_, _, _| {},
    )
}

pub(crate) fn link_clips(session: &mut Session, args: ClipsArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    if refs.len() < 2 {
        return fail("linking needs at least two clips");
    }
    one_step(session, timeline, Some(CommandLabel::LinkClips), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(LinkClips::new(timeline, refs.clone())),
        );
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn unlink_clips(session: &mut Session, args: ClipsArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    let tl = &session.project.timelines[timeline];
    let mut groups = HashSet::new();
    let targets: Vec<ClipRef> = refs
        .iter()
        .copied()
        .filter(|&(track, id)| {
            tl.clip(track, id)
                .and_then(|c| c.linked_group)
                .is_some_and(|group| groups.insert(group))
        })
        .collect();
    if targets.is_empty() {
        return fail("none of these clips is linked");
    }
    one_step(session, timeline, Some(CommandLabel::UnlinkClips), |s| {
        for (track, id) in targets {
            s.history.do_command(
                &mut s.project,
                Box::new(UnlinkClip::new(timeline, track, id)),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn palette(color: PaletteColor) -> ClipColor {
    match color {
        PaletteColor::Red => ClipColor::Red,
        PaletteColor::Orange => ClipColor::Orange,
        PaletteColor::Yellow => ClipColor::Yellow,
        PaletteColor::Green => ClipColor::Green,
        PaletteColor::Cyan => ClipColor::Cyan,
        PaletteColor::Blue => ClipColor::Blue,
        PaletteColor::Indigo => ClipColor::Indigo,
        PaletteColor::Purple => ClipColor::Purple,
        PaletteColor::Magenta => ClipColor::Magenta,
        PaletteColor::Rose => ClipColor::Rose,
        PaletteColor::Slate => ClipColor::Slate,
        PaletteColor::Gray => ClipColor::Gray,
    }
}

fn clip_color(color: ClipColorArg) -> Option<ClipColor> {
    Some(match color {
        ClipColorArg::Red => ClipColor::Red,
        ClipColorArg::Orange => ClipColor::Orange,
        ClipColorArg::Yellow => ClipColor::Yellow,
        ClipColorArg::Green => ClipColor::Green,
        ClipColorArg::Cyan => ClipColor::Cyan,
        ClipColorArg::Blue => ClipColor::Blue,
        ClipColorArg::Indigo => ClipColor::Indigo,
        ClipColorArg::Purple => ClipColor::Purple,
        ClipColorArg::Magenta => ClipColor::Magenta,
        ClipColorArg::Rose => ClipColor::Rose,
        ClipColorArg::Slate => ClipColor::Slate,
        ClipColorArg::Gray => ClipColor::Gray,
        ClipColorArg::None => return None,
    })
}

pub(crate) fn set_clip_color(session: &mut Session, args: SetClipColorArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
    }
    one_step(
        session,
        timeline,
        Some(CommandLabel::ClipDisplayColor),
        |s| {
            s.history.do_command(
                &mut s.project,
                Box::new(SetClipsDisplayColor::new(
                    timeline,
                    refs.clone(),
                    clip_color(args.color),
                )),
            );
            Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
        },
    )
}

pub(crate) fn set_clip_masks(session: &mut Session, args: SetClipMasksArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (track, id) = ids::clip_ref(&session.project, timeline, &args.clip_id)?;
    ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
    ensure_unlocked(&session.project, timeline, track)?;
    let resolution = session.project.timelines[timeline].resolution;
    let masks = args
        .masks
        .iter()
        .map(|m| clip_mask(m, resolution))
        .collect::<Result<Vec<_>>>()?;
    let refs = [(track, id)];
    one_step(session, timeline, Some(CommandLabel::Masks), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::set_clip_masks(timeline, track, id, masks)),
        );
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

fn clip_mask(arg: &MaskArg, resolution: (u32, u32)) -> Result<vv_core::ClipMask> {
    use vv_core::{MaskParam as P, MaskShape};
    let shape = match arg.shape {
        MaskShapeArg::Rectangle => MaskShape::Rectangle,
        MaskShapeArg::Ellipse => MaskShape::Ellipse,
        MaskShapeArg::Path => MaskShape::Path,
    };
    let mut mask = vv_core::ClipMask::new(shape, resolution);
    mask.invert = arg.invert;
    mask.mode = match arg.mode.unwrap_or(MaskModeArg::Add) {
        MaskModeArg::Add => vv_core::MaskMode::Add,
        MaskModeArg::Subtract => vv_core::MaskMode::Subtract,
        MaskModeArg::Intersect => vv_core::MaskMode::Intersect,
    };
    if arg.size.is_some_and(|[w, h]| w < 0.0 || h < 0.0) {
        return fail("`size` cannot be negative");
    }
    if arg.feather.is_some_and(|f| f < 0.0) || arg.roundness.is_some_and(|r| r < 0.0) {
        return fail("`feather` and `roundness` cannot be negative");
    }
    if arg.opacity.is_some_and(|o| !(0.0..=100.0).contains(&o)) {
        return fail("`opacity` must be between 0 and 100");
    }
    let values = [
        (P::CenterX, arg.center.map(|c| c[0])),
        (P::CenterY, arg.center.map(|c| c[1])),
        (P::Width, arg.size.map(|s| s[0])),
        (P::Height, arg.size.map(|s| s[1])),
        (P::Rotation, arg.rotation),
        (P::Roundness, arg.roundness),
        (P::Feather, arg.feather),
        (P::Expansion, arg.expansion),
        (P::Opacity, arg.opacity),
    ];
    for (param, value) in values {
        if let Some(value) = value {
            mask.track_mut(param).default = value;
        }
    }
    match (&arg.points, shape) {
        (Some(points), MaskShape::Path) => {
            if points.len() < 3 {
                return fail("a path needs at least 3 points");
            }
            mask.path.default.points = points
                .iter()
                .map(|p| vv_core::PathPoint::corner(*p))
                .collect();
        }
        (None, MaskShape::Path) => return fail("a path mask needs `points`"),
        (Some(_), _) => return fail("`points` is only for a path mask"),
        (None, _) => {}
    }
    Ok(mask)
}

pub(crate) fn set_transition(session: &mut Session, args: SetTransitionArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    if args.duration.is_some_and(|d| d <= 0) {
        return fail("the duration must be at least one frame");
    }
    if args.curve.is_some_and(|c| !(0.0..=1.0).contains(&c)) {
        return fail("`curve` must be between 0 and 1");
    }
    let edge = match args.edge {
        EdgeArg::Start => FadeEdge::In,
        EdgeArg::End => FadeEdge::Out,
    };
    let tl = &session.project.timelines[timeline];
    // Same defaults as a transition dropped from the Effects panel.
    let default = Transition {
        kind: TransitionKind::Push,
        duration: ((tl.fps.as_f64() * 0.45).round() as FrameIdx).max(1),
        direction: PushDirection::Right,
        ease: Ease::InOut,
        curve: 0.5,
        asset: None,
    };
    let mut warnings = Vec::new();
    let mut values = Vec::with_capacity(refs.len());
    for &(track, id) in &refs {
        if args.kind == Some(TransitionKindArg::None) {
            values.push(None);
            continue;
        }
        let clip = tl.clip(track, id).expect("resolved above");
        let current = match edge {
            FadeEdge::In => &clip.effects.transition_in,
            FadeEdge::Out => &clip.effects.transition_out,
        };
        let mut transition = current.clone().unwrap_or_else(|| default.clone());
        let kind = match args.kind {
            Some(TransitionKindArg::CrossDissolve) => Some(TransitionKind::CrossDissolve),
            Some(TransitionKindArg::Push) => Some(TransitionKind::Push),
            _ => None,
        };
        if let Some(kind) = kind
            && kind != transition.kind
        {
            transition.kind = kind;
            transition.ease = Transition::default_ease(kind);
        }
        if let Some(duration) = args.duration {
            transition.duration = duration;
        }
        if let Some(direction) = args.direction {
            transition.direction = match direction {
                DirectionArg::Left => PushDirection::Left,
                DirectionArg::Right => PushDirection::Right,
                DirectionArg::Up => PushDirection::Up,
                DirectionArg::Down => PushDirection::Down,
            };
        }
        if let Some(ease) = args.ease {
            transition.ease = match ease {
                EaseArg::None => Ease::None,
                EaseArg::In => Ease::In,
                EaseArg::Out => Ease::Out,
                EaseArg::InOut => Ease::InOut,
            };
        }
        if let Some(curve) = args.curve {
            transition.curve = curve;
        }
        if transition.duration > clip.timeline_len {
            warnings.push(format!(
                "clip {}: duration cut to the clip's length, {} frames",
                id.0, clip.timeline_len
            ));
            transition.duration = clip.timeline_len;
        }
        values.push(Some(transition));
    }
    one_step(session, timeline, Some(CommandLabel::Transition), |s| {
        for (&(track, id), value) in refs.iter().zip(values) {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::set_clip_transition(
                    timeline, track, id, edge, value,
                )),
            );
        }
        Ok(json!({
            "clips": clips_json(&s.project, timeline, &refs),
            "warnings": warnings,
        }))
    })
}

pub(crate) fn get_markers(session: &Session, args: TimelineArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let markers: Vec<Value> = session.project.timelines[timeline]
        .markers
        .iter()
        .map(marker_json)
        .collect();
    Ok(ToolOutput::json(json!({
        "markers": markers,
        "revision": session.timeline_revision(timeline),
    })))
}

fn check_marker_span(start: FrameIdx, duration: FrameIdx) -> Result<()> {
    if start < 0 || duration < 0 {
        return fail("marker start and duration must not be negative");
    }
    Ok(())
}

pub(crate) fn add_marker(session: &mut Session, args: AddMarkerArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let duration = args.duration.unwrap_or(0);
    check_marker_span(args.at, duration)?;
    let marker = Marker {
        id: session.project.timelines[timeline].alloc_marker_id(),
        start: args.at,
        duration,
        note: args.note.unwrap_or_default(),
        color: args.color.map_or_else(Marker::default_color, palette),
        beat: false,
    };
    one_step(session, timeline, None, |s| {
        let value = marker_json(&marker);
        s.history
            .do_command(&mut s.project, Box::new(SetMarker::add(timeline, marker)));
        Ok(value)
    })
}

pub(crate) fn edit_marker(session: &mut Session, args: EditMarkerArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let id = ids::marker_id(&session.project, timeline, &args.marker_id)?;
    let mut marker = session.project.timelines[timeline]
        .marker(id)
        .expect("found above")
        .clone();
    if let Some(at) = args.at {
        marker.start = at;
    }
    if let Some(duration) = args.duration {
        marker.duration = duration;
    }
    if let Some(note) = args.note {
        marker.note = note;
    }
    if let Some(color) = args.color {
        marker.color = palette(color);
    }
    check_marker_span(marker.start, marker.duration)?;
    one_step(session, timeline, None, |s| {
        let value = marker_json(&marker);
        s.history
            .do_command(&mut s.project, Box::new(SetMarker::edit(timeline, marker)));
        Ok(value)
    })
}

pub(crate) fn delete_marker(session: &mut Session, args: MarkerArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let id = ids::marker_id(&session.project, timeline, &args.marker_id)?;
    one_step(session, timeline, None, |s| {
        s.history
            .do_command(&mut s.project, Box::new(SetMarker::remove(timeline, id)));
        Ok(json!({ "deleted": args.marker_id }))
    })
}

pub(crate) fn resolve_subtitle_template(
    template_id: &str,
) -> Result<&'static vv_core::SubtitleTemplate> {
    vv_core::SubtitleTemplate::find(template_id).ok_or_else(|| {
        let valid: Vec<&str> = vv_core::captions::TEMPLATES.iter().map(|t| t.id).collect();
        ToolError(format!(
            "unknown subtitle template \"{template_id}\": one of {}",
            valid.join(", ")
        ))
    })
}

pub(crate) fn resolve_subtitle_track(
    project: &Project,
    timeline: TimelineId,
    track: Option<&str>,
) -> Result<Option<usize>> {
    let Some(name) = track else {
        return Ok(None);
    };
    let index = ids::track_index(project, timeline, name)?;
    ensure_kind(project, timeline, index, TrackKind::Video)?;
    ensure_unlocked(project, timeline, index)?;
    Ok(Some(index))
}

pub(crate) fn commit_captions(
    session: &mut Session,
    timeline: TimelineId,
    target_track: Option<usize>,
    template: &'static vv_core::SubtitleTemplate,
    language: String,
    words: Vec<vv_core::CaptionWord>,
    linked: bool,
) -> ToolResult {
    let clips = vv_core::captions::build_clips(&mut session.project, timeline, &words, template);
    let captions = vv_core::Captions {
        language: language.clone(),
        words: words.clone(),
        template: template.id.to_owned(),
        linked,
    };
    let mut cmd = vv_core::SetCaptions::new(timeline, Some(captions), clips);
    if let Some(track) = target_track {
        cmd = cmd.on_track(track);
    }
    one_step(session, timeline, Some(CommandLabel::SetCaptions), |s| {
        s.history.do_command(&mut s.project, Box::new(cmd));
        let track_idx = target_track
            .or_else(|| vv_core::captions::subtitle_track(&s.project.timelines[timeline]))
            .expect("subtitle track exists");
        let refs: Vec<ClipRef> = s.project.timelines[timeline].tracks[track_idx]
            .clips
            .iter()
            .map(|c| (track_idx, c.id))
            .collect();
        Ok(json!({
            "template_id": template.id,
            "language": language,
            "track": track_name(&s.project, timeline, track_idx),
            "words_count": words.len(),
            "clip_count": refs.len(),
            "clips": clips_json(&s.project, timeline, &refs),
        }))
    })
}

pub(crate) fn apply_subtitle_template(
    session: &mut Session,
    args: ApplySubtitleTemplateArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let template = resolve_subtitle_template(&args.template_id)?;
    let target_track = resolve_subtitle_track(&session.project, timeline, args.track.as_deref())?;
    let stored = session.project.captions.get(&timeline);
    let words: Vec<vv_core::CaptionWord> = match args.words {
        Some(words) => words
            .into_iter()
            .map(|w| vv_core::CaptionWord {
                text: w.text,
                start_ms: w.start_ms,
                end_ms: w.end_ms.max(w.start_ms),
            })
            .collect(),
        None => stored
            .map(|c| c.words.clone())
            .ok_or_else(|| {
                ToolError(
                    "no stored captions on this timeline: pass `words` or run `generate_captions` first"
                        .into(),
                )
            })?,
    };
    if words.is_empty() {
        return fail("caption words must not be empty");
    }
    let language = args
        .language
        .or_else(|| stored.map(|c| c.language.clone()))
        .unwrap_or_default();
    commit_captions(
        session,
        timeline,
        target_track,
        template,
        language,
        words,
        args.linked,
    )
}

pub(crate) fn apply_filter(session: &mut Session, args: ApplyFilterArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    if args.remove {
        return one_step(session, timeline, Some(CommandLabel::ApplyPreset), |s| {
            for &(track, id) in &refs {
                let mut effects = s.project.timelines[timeline]
                    .clip(track, id)
                    .expect("found above")
                    .effects
                    .clone();
                effects.assets.retain(|a| a.id != args.asset_id);
                s.history.do_command(
                    &mut s.project,
                    Box::new(vv_core::SetClipValue::new(
                        timeline,
                        track,
                        id,
                        CommandLabel::ApplyPreset,
                        effects,
                        |clip| &mut clip.effects,
                    )),
                );
            }
            Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
        });
    }
    let library = vv_render::assets::library();
    let asset = library
        .get(&args.asset_id)
        .ok_or_else(|| ToolError(format!("unknown asset \"{}\"", args.asset_id)))?;
    let mut params: Vec<f32> = asset.params.iter().map(|p| p.default).collect();
    if let Some(given) = &args.params {
        if given.len() > params.len() {
            return fail(format!(
                "asset \"{}\" accepts at most {} params, got {}",
                args.asset_id,
                params.len(),
                given.len()
            ));
        }
        for (i, &val) in given.iter().enumerate() {
            let p = &asset.params[i];
            if !val.is_finite() {
                return fail(format!("param \"{}\" must be finite", p.id));
            }
            params[i] = val.clamp(p.min, p.max);
        }
    } else if let Some(intensity) = args.intensity {
        if params.is_empty() {
            return fail(format!("asset \"{}\" has no parameters", args.asset_id));
        }
        if !intensity.is_finite() {
            return fail("`intensity` must be finite");
        }
        let idx = asset
            .params
            .iter()
            .position(|p| matches!(p.id.as_str(), "intensity" | "amount" | "strength"))
            .unwrap_or(0);
        let p = &asset.params[idx];
        params[idx] = intensity.clamp(p.min, p.max);
    }
    let enabled = args.enabled.unwrap_or(true);
    let mut fx = vv_core::AssetFx::new(args.asset_id.clone(), params.clone());
    fx.enabled = enabled;
    one_step(session, timeline, Some(CommandLabel::ApplyPreset), |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            if args.replace {
                effects.assets = vec![fx.clone()];
            } else if let Some(existing) = effects.assets.iter_mut().find(|a| a.id == fx.id) {
                *existing = fx.clone();
            } else {
                effects.assets.push(fx.clone());
            }
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::SetClipValue::new(
                    timeline,
                    track,
                    id,
                    CommandLabel::ApplyPreset,
                    effects,
                    |clip| &mut clip.effects,
                )),
            );
        }
        Ok(json!({
            "asset_id": fx.id,
            "params": params,
            "enabled": enabled,
            "clips": clips_json(&s.project, timeline, &refs),
        }))
    })
}

fn resolve_anim_preset(
    name: &str,
    lookup: fn(&str) -> Option<vv_core::text_anim::AnimDescriptor>,
    kind: &str,
) -> Result<Option<vv_core::text_anim::AnimDescriptor>> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    lookup(trimmed)
        .map(Some)
        .ok_or_else(|| ToolError(format!("unknown {kind} animation preset \"{trimmed}\"")))
}

pub(crate) fn set_title_style(session: &mut Session, args: SetTitleStyleArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, id) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
        let clip = session.project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        if !matches!(clip.source, ClipSource::Text) {
            return fail(format!("clip {} is not a title clip", id.0));
        }
    }
    if args.size.is_some_and(|s| !s.is_finite() || s <= 0.0) {
        return fail("`size` must be positive");
    }
    if args.font_weight.is_some_and(|w| !(100..=900).contains(&w)) {
        return fail("`font_weight` must be between 100 and 900");
    }
    if args
        .anim_enter_duration
        .is_some_and(|d| !d.is_finite() || d <= 0.0)
    {
        return fail("`anim_enter_duration` must be positive");
    }
    let color = args.color.map(rgba).transpose()?;
    let stroke_color = args
        .stroke
        .as_ref()
        .and_then(|s| s.color)
        .map(rgba)
        .transpose()?;
    let shadow_color = args
        .shadow
        .as_ref()
        .and_then(|s| s.color)
        .map(rgba)
        .transpose()?;
    let bg_color = args
        .background
        .as_ref()
        .and_then(|b| b.color)
        .map(rgba)
        .transpose()?;
    let bg_outline = args
        .background
        .as_ref()
        .and_then(|b| b.outline_color)
        .map(rgba)
        .transpose()?;
    let enter_preset = args
        .anim_enter
        .as_deref()
        .map(|name| {
            resolve_anim_preset(
                name,
                |id| {
                    vv_core::text_anim_presets::subtitle_in(id)
                        .or_else(|| vv_core::text_anim_presets::in_preset(id))
                },
                "enter",
            )
        })
        .transpose()?;
    let exit_preset = args
        .anim_exit
        .as_deref()
        .map(|name| resolve_anim_preset(name, vv_core::text_anim_presets::out_preset, "exit"))
        .transpose()?;
    let loop_preset = args
        .anim_loop
        .as_deref()
        .map(|name| resolve_anim_preset(name, vv_core::text_anim_presets::loop_preset, "loop"))
        .transpose()?;
    one_step(session, timeline, None, |s| {
        for &(track, id) in &refs {
            let clip = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above");
            let mut effects = clip.effects.clone();
            let mut title = effects.title.clone().unwrap_or_default();
            if let Some(text) = &args.text {
                title.content = vv_core::Keyframed::constant(text.clone());
            }
            if let Some(family) = &args.font_family {
                title.font_family = family.clone();
            }
            if let Some(weight) = args.font_weight {
                title.font_weight = weight;
            }
            if let Some(italic) = args.italic {
                title.italic = italic;
            }
            if let Some(size) = args.size {
                title.size = size;
            }
            if let Some(color) = color {
                title.color = color;
            }
            if let Some(case) = args.case {
                title.case = match case {
                    FontCaseArg::Mixed => vv_core::FontCase::Mixed,
                    FontCaseArg::Upper => vv_core::FontCase::Upper,
                    FontCaseArg::Lower => vv_core::FontCase::Lower,
                    FontCaseArg::Title => vv_core::FontCase::Title,
                };
            }
            if let Some(align) = args.align {
                title.align = match align {
                    TextAlignArg::Left => vv_core::TextAlign::Left,
                    TextAlignArg::Center => vv_core::TextAlign::Center,
                    TextAlignArg::Right => vv_core::TextAlign::Right,
                    TextAlignArg::Justify => vv_core::TextAlign::Justify,
                };
            }
            if let Some(position) = args.position {
                title.position = position;
            }
            if let Some(tracking) = args.tracking {
                title.tracking = tracking;
            }
            if let Some(line_spacing) = args.line_spacing {
                title.line_spacing = line_spacing;
            }
            if let Some(stroke_arg) = &args.stroke {
                if stroke_arg.enabled == Some(false) {
                    title.style.strokes.clear();
                } else {
                    let mut stroke = title.style.strokes.first().cloned().unwrap_or_default();
                    if let Some(c) = stroke_color {
                        stroke.color = c;
                    }
                    if let Some(w) = stroke_arg.width {
                        stroke.width = w.max(0.0);
                    }
                    if let Some(join) = stroke_arg.join {
                        stroke.join = match join {
                            StrokeJoinArg::Round => vv_core::text_style::StrokeJoin::Round,
                            StrokeJoinArg::Miter => vv_core::text_style::StrokeJoin::Miter,
                            StrokeJoinArg::Bevel => vv_core::text_style::StrokeJoin::Bevel,
                        };
                    }
                    if title.style.strokes.is_empty() {
                        title.style.strokes.push(stroke);
                    } else {
                        title.style.strokes[0] = stroke;
                    }
                }
            }
            if let Some(shadow_arg) = &args.shadow {
                if shadow_arg.as_filter {
                    effects
                        .filters
                        .retain(|f| f.kind != vv_core::FilterKind::DropShadow);
                    if shadow_arg.enabled != Some(false) {
                        let height = s.project.timelines[timeline].resolution.1 as f32;
                        let mut filter = vv_core::ClipFilter::new(vv_core::FilterKind::DropShadow);
                        filter.radius =
                            vv_core::Keyframed::constant(shadow_arg.blur.unwrap_or(height * 0.004));
                        filter.amount =
                            vv_core::Keyframed::constant(shadow_arg.opacity.unwrap_or(100.0));
                        filter.grow =
                            vv_core::Keyframed::constant(shadow_arg.grow.unwrap_or(height * 0.003));
                        filter.offset = shadow_arg
                            .offset
                            .unwrap_or([0.0, 0.0])
                            .map(vv_core::Keyframed::constant);
                        filter.color = shadow_color.unwrap_or(Rgba::BLACK);
                        effects.filters.push(filter);
                    }
                } else if shadow_arg.enabled == Some(false) {
                    title.style.shadows.clear();
                } else {
                    let mut shadow = title.style.shadows.first().cloned().unwrap_or_default();
                    if let Some(c) = shadow_color {
                        shadow.color = c;
                    }
                    if let Some(o) = shadow_arg.offset {
                        shadow.offset = o;
                    }
                    if let Some(b) = shadow_arg.blur {
                        shadow.blur = b.max(0.0);
                    }
                    if let Some(op) = shadow_arg.opacity {
                        shadow.opacity = op.clamp(0.0, 100.0);
                    }
                    if title.style.shadows.is_empty() {
                        title.style.shadows.push(shadow);
                    } else {
                        title.style.shadows[0] = shadow;
                    }
                }
            }
            if let Some(bg_arg) = &args.background {
                let bg = &mut title.background;
                bg.enabled = bg_arg.enabled.unwrap_or(true);
                if let Some(c) = bg_color {
                    bg.color = c;
                }
                if let Some(op) = bg_arg.opacity {
                    bg.opacity = op.clamp(0.0, 100.0);
                }
                if let Some(r) = bg_arg.corner_radius {
                    bg.corner_radius = r.clamp(0.0, 0.5);
                }
                if let Some(p) = bg_arg.padding {
                    bg.padding = p.max(0.0);
                }
                if let Some(oc) = bg_outline {
                    bg.outline_color = oc;
                }
                if let Some(ow) = bg_arg.outline_width {
                    bg.outline_width = ow.max(0.0);
                }
                if let Some(w) = bg_arg.width {
                    bg.width = w.max(0.0);
                }
                if let Some(h) = bg_arg.height {
                    bg.height = h.max(0.0);
                }
                if let Some(shape) = bg_arg.shape {
                    bg.shape = match shape {
                        BackgroundShapeArg::RoundedRect => {
                            vv_core::text_style::BackgroundShape::RoundedRect
                        }
                        BackgroundShapeArg::Pill => vv_core::text_style::BackgroundShape::Pill,
                    };
                }
                if let Some(rot) = bg_arg.rotation {
                    bg.rotation = rot;
                }
            }
            if let Some(enter) = &enter_preset {
                title.anim.enter = enter.clone();
            }
            if let Some(dur) = args.anim_enter_duration
                && let Some(enter) = &mut title.anim.enter
            {
                enter.duration = dur;
            }
            if let Some(exit) = &exit_preset {
                title.anim.exit = exit.clone();
            }
            if let Some(lp) = &loop_preset {
                title.anim.looped = lp.clone();
            }
            effects.title = Some(title);
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::SetClipValue::new(
                    timeline,
                    track,
                    id,
                    CommandLabel::Title,
                    effects,
                    |clip| &mut clip.effects,
                )),
            );
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

fn parse_batch_op(op: &BatchOp, default_timeline: Option<&str>) -> Result<ToolCall> {
    let mut args = if op.args.is_null() {
        json!({})
    } else {
        op.args.clone()
    };
    if let (Some(tl), Some(obj)) = (default_timeline, args.as_object_mut()) {
        obj.entry("timeline_id").or_insert_with(|| json!(tl));
    }
    fn de<T: serde::de::DeserializeOwned>(name: &str, v: Value) -> Result<T> {
        serde_json::from_value(v).map_err(|e| ToolError(format!("invalid args for `{name}`: {e}")))
    }
    let name = op.tool.as_str();
    Ok(match name {
        "add_track" => ToolCall::AddTrack(de(name, args)?),
        "set_track" => ToolCall::SetTrack(de(name, args)?),
        "set_mixer" => ToolCall::SetMixer(de(name, args)?),
        "set_mixer_effects" => ToolCall::SetMixerEffects(de(name, args)?),
        "insert_clip" => ToolCall::InsertClip(de(name, args)?),
        "split" => ToolCall::Split(de(name, args)?),
        "delete_clips" => ToolCall::DeleteClips(de(name, args)?),
        "delete_ranges" => ToolCall::DeleteRanges(de(name, args)?),
        "move_clips" => ToolCall::MoveClips(de(name, args)?),
        "trim_clip" => ToolCall::TrimClip(de(name, args)?),
        "set_clip_speed" => ToolCall::SetClipSpeed(de(name, args)?),
        "freeze_clips" => ToolCall::FreezeClips(de(name, args)?),
        "set_keyframe" => ToolCall::SetKeyframe(de(name, args)?),
        "remove_keyframe" => ToolCall::RemoveKeyframe(de(name, args)?),
        "move_keyframe" => ToolCall::MoveKeyframe(de(name, args)?),
        "set_keyframe_interpolation" => ToolCall::SetKeyframeInterpolation(de(name, args)?),
        "make_compound" => ToolCall::MakeCompound(de(name, args)?),
        "ungroup_compound" => ToolCall::UngroupCompound(de(name, args)?),
        "set_clip_effects" => ToolCall::SetClipEffects(de(name, args)?),
        "set_cross_transition" => ToolCall::SetCrossTransition(de(name, args)?),
        "set_clip_properties" => ToolCall::SetClipProperties(de(name, args)?),
        "add_title" => ToolCall::AddTitle(de(name, args)?),
        "add_solid_color" => ToolCall::AddSolidColor(de(name, args)?),
        "add_adjustment_clip" => ToolCall::AddAdjustmentClip(de(name, args)?),
        "link_clips" => ToolCall::LinkClips(de(name, args)?),
        "unlink_clips" => ToolCall::UnlinkClips(de(name, args)?),
        "add_marker" => ToolCall::AddMarker(de(name, args)?),
        "edit_marker" => ToolCall::EditMarker(de(name, args)?),
        "delete_marker" => ToolCall::DeleteMarker(de(name, args)?),
        "set_clip_color" => ToolCall::SetClipColor(de(name, args)?),
        "set_clip_masks" => ToolCall::SetClipMasks(de(name, args)?),
        "set_transition" => ToolCall::SetTransition(de(name, args)?),
        "apply_filter" => ToolCall::ApplyFilter(de(name, args)?),
        "set_title_style" => ToolCall::SetTitleStyle(de(name, args)?),
        "apply_subtitle_template" => ToolCall::ApplySubtitleTemplate(de(name, args)?),
        "insert_library_item" => ToolCall::InsertLibraryItem(de(name, args)?),
        "slip_clips" => ToolCall::SlipClips(de(name, args)?),
        "replace_clip_media" => ToolCall::ReplaceClipMedia(de(name, args)?),
        "close_all_gaps" => ToolCall::CloseAllGaps(de(name, args)?),
        "set_clips_reversed" => ToolCall::SetClipsReversed(de(name, args)?),
        "remove_track" => ToolCall::RemoveTrack(de(name, args)?),
        "set_timeline_settings" => ToolCall::SetTimelineSettings(de(name, args)?),
        "copy_clip_attributes" => ToolCall::CopyClipAttributes(de(name, args)?),
        "create_folder" => ToolCall::CreateFolder(de(name, args)?),
        "rename_folder" => ToolCall::RenameFolder(de(name, args)?),
        "move_folder" => ToolCall::MoveFolder(de(name, args)?),
        "delete_folder" => ToolCall::DeleteFolder(de(name, args)?),
        "move_media_to_folder" => ToolCall::MoveMediaToFolder(de(name, args)?),
        "remove_media" => ToolCall::RemoveMedia(de(name, args)?),
        "relink_media" => ToolCall::RelinkMedia(de(name, args)?),
        "set_media_tags" => ToolCall::SetMediaTags(de(name, args)?),
        "set_color_grade" => ToolCall::SetColorGrade(de(name, args)?),
        "set_clip_filter" => ToolCall::SetClipFilter(de(name, args)?),
        "set_clip_canvas" => ToolCall::SetClipCanvas(de(name, args)?),
        "set_clip_blend_mode" => ToolCall::SetClipBlendMode(de(name, args)?),
        "set_clip_cutout" => ToolCall::SetClipCutout(de(name, args)?),
        "set_clip_motion" => ToolCall::SetClipMotion(de(name, args)?),
        "set_clip_voice" => ToolCall::SetClipVoice(de(name, args)?),
        "edit_caption_line" => ToolCall::EditCaptionLine(de(name, args)?),
        "import_srt" => ToolCall::ImportSrt(de(name, args)?),
        "set_beat_markers" => ToolCall::SetBeatMarkers(de(name, args)?),
        "add_audio_effect" => ToolCall::AddAudioEffect(de(name, args)?),
        "remove_audio_effect" => ToolCall::RemoveAudioEffect(de(name, args)?),
        "move_audio_effect" => ToolCall::MoveAudioEffect(de(name, args)?),
        _ => return fail(format!("tool \"{name}\" is not supported in batch_edit")),
    })
}

fn resolve_batch_refs(value: &mut Value, prev: &[Value]) {
    match value {
        Value::String(s) if s.starts_with('$') => {
            if let Some(resolved) = lookup_batch_ref(s, prev) {
                *value = resolved;
            }
        }
        Value::Array(items) => {
            for item in items {
                resolve_batch_refs(item, prev);
            }
        }
        Value::Object(map) => {
            for v in map.values_mut() {
                resolve_batch_refs(v, prev);
            }
        }
        _ => {}
    }
}

fn lookup_batch_ref(expr: &str, prev: &[Value]) -> Option<Value> {
    let rest = expr.strip_prefix('$')?;
    let idx_end = rest.find(['.', '[']).unwrap_or(rest.len());
    let idx: usize = rest[..idx_end].parse().ok()?;
    let mut cur = prev.get(idx)?;
    let mut path = &rest[idx_end..];
    while !path.is_empty() {
        if let Some(stripped) = path.strip_prefix('.') {
            let end = stripped.find(['.', '[']).unwrap_or(stripped.len());
            cur = cur.get(&stripped[..end])?;
            path = &stripped[end..];
        } else if let Some(stripped) = path.strip_prefix('[') {
            let end = stripped.find(']')?;
            let index: usize = stripped[..end].parse().ok()?;
            cur = cur.get(index)?;
            path = &stripped[end + 1..];
        } else {
            return None;
        }
    }
    Some(cur.clone())
}

pub fn batch_edit(
    session: &mut Session,
    args: BatchEditArgs,
    ext: &mut dyn FnMut(&mut Session, ToolCall) -> std::result::Result<crate::Dispatch, ToolCall>,
) -> ToolResult {
    if args.ops.is_empty() {
        return fail("batch_edit requires at least one op");
    }
    let default_tl = match &args.timeline_id {
        Some(id) => {
            let tl = ids::timeline_id(&session.project, id)?;
            ids::check_revision(session, tl, args.if_revision.as_deref())?;
            Some(tl)
        }
        None => None,
    };
    let before = session.history.position();
    let mark = session.history.begin_group();
    let mut results = Vec::with_capacity(args.ops.len());
    let mut raw_outputs: Vec<Value> = Vec::with_capacity(args.ops.len());
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut aborted = false;
    for (index, op) in args.ops.iter().enumerate() {
        let mut resolved_op = op.clone();
        resolve_batch_refs(&mut resolved_op.args, &raw_outputs);
        let outcome = match parse_batch_op(&resolved_op, args.timeline_id.as_deref()) {
            Ok(call) => match ext(session, call) {
                Ok(crate::Dispatch::Handled(res)) => res,
                Ok(crate::Dispatch::Deferred(_)) => Err(ToolError(
                    "deferred tools are not supported in batch_edit".into(),
                )),
                Err(call) => match crate::dispatch(session, call) {
                    crate::Dispatch::Handled(res) => res,
                    crate::Dispatch::Deferred(_) => Err(ToolError(
                        "deferred tools are not supported in batch_edit".into(),
                    )),
                },
            },
            Err(e) => Err(e),
        };
        match outcome {
            Ok(out) => {
                succeeded += 1;
                raw_outputs.push(out.value.clone());
                results.push(json!({
                    "index": index,
                    "tool": op.tool,
                    "ok": true,
                    "result": out.value,
                }));
            }
            Err(err) => {
                failed += 1;
                raw_outputs.push(Value::Null);
                results.push(json!({
                    "index": index,
                    "tool": op.tool,
                    "ok": false,
                    "error": err.0,
                }));
                if args.stop_on_error {
                    aborted = true;
                    break;
                }
            }
        }
    }
    session.history.end_group(mark);
    if aborted && args.atomic {
        if session.history.position() > before {
            session.history.undo(&mut session.project);
        }
        if let Some(tl) = default_tl {
            session.sync_timeline_media(tl);
        }
        let msg = results
            .last()
            .and_then(|r| r.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("batch_edit failed");
        return Err(ToolError(format!(
            "batch_edit rolled back at op {}: {msg}",
            results.len() - 1
        )));
    }
    let mut response = json!({
        "results": results,
        "succeeded": succeeded,
        "failed": failed,
    });
    if let Some(tl) = default_tl {
        session.sync_timeline_media(tl);
        response["revision"] = json!(session.timeline_revision(tl));
    }
    Ok(ToolOutput::json(response))
}

#[cfg(test)]
#[path = "tests/edit_tools.rs"]
mod tests;
