//! Additional editing, pool, color, canvas, cutout, motion, voice, captions,
//! beat-sync and audio-mixer tools.

use std::path::PathBuf;

use serde_json::{Value, json};
use vv_core::edit;
use vv_core::motion::{Motion, WigglePreset};
use vv_core::{
    AudioEffect, AudioEffectKind, BlendMode, Canvas, ClipFilter, ClipSource, CommandLabel,
    CutoutSettings, FilterKind, FolderId, GradeParam, Id, Keyframed, MediaFolder, MixerChannel,
    NormalizeMode, ProcessingPrecision, Rational, Rgba, TimelineId, TrackKind, VoiceEffect,
};
use vv_session::Session;

use crate::edit_tools::{
    clips_json, commit_captions, ensure_kind, ensure_unlocked, one_step, palette,
    resolve_subtitle_template, resolve_subtitle_track, rgba,
};
use crate::ids::{self, key_to_string};
use crate::json::{marker_json, media_json, timeline_json};
use crate::tools::*;

type Result<T> = std::result::Result<T, ToolError>;

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(ToolError(message.into()))
}

fn folder_id(session: &Session, raw: &str) -> Result<FolderId> {
    let parsed: u64 = raw
        .trim()
        .parse()
        .map_err(|_| ToolError(format!("malformed folder id \"{raw}\"")))?;
    let id = FolderId::from_raw(parsed);
    session
        .project
        .folders
        .contains_key(id)
        .then_some(id)
        .ok_or_else(|| ToolError(format!("unknown folder id \"{raw}\"")))
}

fn mixer_channel(
    project: &vv_core::Project,
    timeline: TimelineId,
    name: &str,
) -> Result<MixerChannel> {
    if name == "master" {
        Ok(MixerChannel::Master)
    } else {
        let track = ids::track_index(project, timeline, name)?;
        ensure_kind(project, timeline, track, TrackKind::Audio)?;
        ensure_unlocked(project, timeline, track)?;
        Ok(MixerChannel::Track(track))
    }
}

pub(crate) fn slip_clips(session: &mut Session, args: SlipClipsArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(project, timeline, &args.clip_ids)?;
    for &(track, id) in &refs {
        ensure_unlocked(project, timeline, track)?;
        let clip = project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        let Some((min, max)) = edit::slip_range(project, clip) else {
            return fail(format!(
                "clip {} cannot be slipped (not a media clip)",
                id.0
            ));
        };
        if !(min..=max).contains(&args.delta) {
            return fail(format!(
                "clip {} can slip from {min} to {max} frames, got {}",
                id.0, args.delta
            ));
        }
    }
    one_step(session, timeline, Some(CommandLabel::SlipClips), |s| {
        edit::slip_clips(&mut s.project, &mut s.history, timeline, &refs, args.delta);
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn replace_clip_media(session: &mut Session, args: ReplaceClipMediaArgs) -> ToolResult {
    let project = &session.project;
    let timeline = ids::timeline_id(project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let clip_ref = ids::clip_ref(project, timeline, &args.clip_id)?;
    ensure_unlocked(project, timeline, clip_ref.0)?;
    let media = ids::media_id(project, &args.media_id)?;
    let source_in = args.source_in.unwrap_or(0);
    if source_in < 0 {
        return fail("`source_in` must not be negative");
    }
    one_step(session, timeline, Some(CommandLabel::ReplaceClip), |s| {
        if !edit::replace_clip_media(
            &mut s.project,
            &mut s.history,
            timeline,
            clip_ref,
            media,
            source_in,
        ) {
            return fail("cannot replace clip with that media (incompatible kind or missing)");
        }
        Ok(json!({ "clips": clips_json(&s.project, timeline, &[clip_ref]) }))
    })
}

pub(crate) fn close_all_gaps(session: &mut Session, args: CloseAllGapsArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let gaps = edit::timeline_gaps(&session.project, timeline);
    let gaps_json: Vec<Value> = gaps.iter().map(|&(s, e)| json!([s, e])).collect();
    if args.dry_run || gaps.is_empty() {
        return Ok(ToolOutput::json(json!({
            "gaps": gaps_json,
            "closed": 0,
            "revision": session.timeline_revision(timeline),
        })));
    }
    one_step(session, timeline, Some(CommandLabel::RippleDelete), |s| {
        let closed = edit::close_all_gaps(&mut s.project, &mut s.history, timeline);
        Ok(json!({
            "gaps": gaps_json,
            "closed": closed,
            "timeline": timeline_json(s, timeline),
        }))
    })
}

pub(crate) fn set_clips_reversed(session: &mut Session, args: SetClipsReversedArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, id) in &refs {
        ensure_unlocked(&session.project, timeline, track)?;
        let clip = session.project.timelines[timeline]
            .clip(track, id)
            .expect("found above");
        if !matches!(clip.source, ClipSource::Media(_)) {
            return fail(format!("clip {} is not a media clip", id.0));
        }
    }
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::SetClipsReversed::new(
                timeline,
                refs.clone(),
                args.reversed,
            )),
        );
        Ok(json!({
            "reversed": args.reversed,
            "clips": clips_json(&s.project, timeline, &refs),
        }))
    })
}

pub(crate) fn remove_track(session: &mut Session, args: RemoveTrackArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let index = ids::track_index(&session.project, timeline, &args.track)?;
    ensure_unlocked(&session.project, timeline, index)?;
    if session.project.timelines[timeline].tracks.len() <= 1 {
        return fail("cannot remove the last track of a timeline");
    }
    one_step(session, timeline, Some(CommandLabel::RemoveTrack), |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::RemoveTrack::new(timeline, index)),
        );
        Ok(json!({
            "removed": args.track,
            "timeline": timeline_json(s, timeline),
        }))
    })
}

pub(crate) fn set_timeline_settings(
    session: &mut Session,
    args: SetTimelineSettingsArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if args.fps.is_none() && args.resolution.is_none() && args.precision.is_none() {
        return fail("pass at least one of fps, resolution or precision");
    }
    if let Some([num, den]) = args.fps
        && (num <= 0 || den <= 0)
    {
        return fail(format!("invalid fps {num}/{den}"));
    }
    if let Some([w, h]) = args.resolution
        && (w == 0 || h == 0)
    {
        return fail(format!("invalid resolution {w}x{h}"));
    }
    one_step(session, timeline, None, |s| {
        if let Some([num, den]) = args.fps {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::SetTimelineFps::new(
                    timeline,
                    Rational::new(num, den),
                )),
            );
        }
        if let Some([w, h]) = args.resolution {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::SetTimelineResolution::new(timeline, (w, h))),
            );
        }
        if let Some(precision) = args.precision {
            let p = match precision {
                PrecisionArg::Fast => ProcessingPrecision::Standard,
                PrecisionArg::High => ProcessingPrecision::High,
            };
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::SetProcessingPrecision::new(p)),
            );
        }
        Ok(json!({ "timeline": timeline_json(s, timeline) }))
    })
}

pub(crate) fn copy_clip_attributes(
    session: &mut Session,
    args: CopyClipAttributesArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let (src_track, src_id) = ids::clip_ref(&session.project, timeline, &args.source_clip_id)?;
    let targets = ids::clip_refs(&session.project, timeline, &args.target_clip_ids)?;
    for &(track, _) in &targets {
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let src = session.project.timelines[timeline]
        .clip(src_track, src_id)
        .expect("found above")
        .clone();
    one_step(
        session,
        timeline,
        Some(CommandLabel::PasteAttributes),
        |s| {
            for &(track, id) in &targets {
                if id == src_id {
                    continue;
                }
                let target = s.project.timelines[timeline]
                    .clip(track, id)
                    .expect("found above");
                let mut effects = target.effects.clone();
                if args.transform {
                    effects.transform = src.effects.transform.clone();
                }
                if args.filters {
                    effects.filters = src.effects.filters.clone();
                }
                if args.assets {
                    effects.assets = src.effects.assets.clone();
                }
                if args.masks {
                    effects.masks = src.effects.masks.clone();
                }
                if args.blend_mode {
                    effects.blend_mode = src.effects.blend_mode;
                }
                if args.gain {
                    effects.gain_db = src.effects.gain_db.clone();
                }
                s.history.do_command(
                    &mut s.project,
                    Box::new(vv_core::SetClipValue::new(
                        timeline,
                        track,
                        id,
                        CommandLabel::PasteAttributes,
                        effects,
                        |clip| &mut clip.effects,
                    )),
                );
                if args.fades {
                    let len = s.project.timelines[timeline]
                        .clip(track, id)
                        .expect("found above")
                        .timeline_len;
                    s.history.do_command(
                        &mut s.project,
                        Box::new(vv_core::SetClipFade::new(
                            timeline,
                            track,
                            id,
                            vv_core::FadeEdge::In,
                            src.fade_in.min(len),
                        )),
                    );
                    s.history.do_command(
                        &mut s.project,
                        Box::new(vv_core::SetClipFade::new(
                            timeline,
                            track,
                            id,
                            vv_core::FadeEdge::Out,
                            src.fade_out.min(len),
                        )),
                    );
                }
            }
            Ok(json!({ "clips": clips_json(&s.project, timeline, &targets) }))
        },
    )
}

pub(crate) fn get_history(session: &Session) -> ToolResult {
    let labels: Vec<String> = session.history.labels().map(|l| format!("{l:?}")).collect();
    let position = session.history.position();
    Ok(ToolOutput::json(json!({
        "position": position,
        "total": labels.len(),
        "can_undo": position > 0,
        "can_redo": position < labels.len(),
        "labels": labels,
    })))
}

// --- Pool & folders ---

pub(crate) fn create_folder(session: &mut Session, args: CreateFolderArgs) -> ToolResult {
    let name = args.name.trim();
    if name.is_empty() {
        return fail("folder name must not be empty");
    }
    let parent = args
        .parent
        .as_deref()
        .map(|p| folder_id(session, p))
        .transpose()?;
    let mut batch = vv_core::pool::AddEntities::new(CommandLabel::NewFolder);
    let id = batch.folder(
        &mut session.project,
        MediaFolder {
            name: name.to_owned(),
            parent,
        },
    );
    session
        .history
        .do_command(&mut session.project, Box::new(batch));
    Ok(ToolOutput::json(json!({
        "id": key_to_string(id),
        "name": name,
        "parent": parent.map(key_to_string),
    })))
}

pub(crate) fn rename_folder(session: &mut Session, args: RenameFolderArgs) -> ToolResult {
    let id = folder_id(session, &args.folder_id)?;
    let name = args.name.trim();
    if name.is_empty() {
        return fail("folder name must not be empty");
    }
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::pool::RenameFolder::new(id, name.to_owned())),
    );
    Ok(ToolOutput::json(
        json!({ "id": key_to_string(id), "name": name }),
    ))
}

pub(crate) fn move_folder(session: &mut Session, args: MoveFolderArgs) -> ToolResult {
    let id = folder_id(session, &args.folder_id)?;
    let parent = args
        .parent
        .as_deref()
        .map(|p| folder_id(session, p))
        .transpose()?;
    if parent == Some(id) {
        return fail("cannot move a folder inside itself");
    }
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::pool::MoveFolder::new(id, parent)),
    );
    Ok(ToolOutput::json(json!({
        "id": key_to_string(id),
        "parent": parent.map(key_to_string),
    })))
}

pub(crate) fn delete_folder(session: &mut Session, args: FolderArgs) -> ToolResult {
    let id = folder_id(session, &args.folder_id)?;
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::pool::DeleteFolder::new(id)),
    );
    Ok(ToolOutput::json(json!({ "deleted": args.folder_id })))
}

pub(crate) fn move_media_to_folder(
    session: &mut Session,
    args: MoveMediaToFolderArgs,
) -> ToolResult {
    if args.media_ids.is_empty() {
        return fail("media_ids must not be empty");
    }
    let media: Vec<vv_core::MediaId> = args
        .media_ids
        .iter()
        .map(|id| ids::media_id(&session.project, id))
        .collect::<Result<_>>()?;
    let folder = args
        .folder_id
        .as_deref()
        .map(|p| folder_id(session, p))
        .transpose()?;
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::pool::SetMediaFolder::new(media, folder)),
    );
    Ok(ToolOutput::json(json!({
        "moved": args.media_ids.len(),
        "folder": folder.map(key_to_string),
    })))
}

pub(crate) fn remove_media(session: &mut Session, args: MediaIdArgs) -> ToolResult {
    let id = ids::media_id(&session.project, &args.media_id)?;
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::RemoveMedia::new(id)),
    );
    Ok(ToolOutput::json(json!({ "removed": args.media_id })))
}

pub(crate) fn relink_media(session: &mut Session, args: RelinkMediaArgs) -> ToolResult {
    let id = ids::media_id(&session.project, &args.media_id)?;
    let path = PathBuf::from(&args.path);
    if !path.is_file() {
        return fail(format!("file does not exist: {}", path.display()));
    }
    let meta = vv_media::probe_media(&path)
        .map_err(|e| ToolError(format!("cannot probe {}: {e}", path.display())))?;
    let hash = vv_media::content_fingerprint(&path).unwrap_or(0);
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::SetMediaPath::new(id, path, hash, Some(meta))),
    );
    Ok(ToolOutput::json(media_json(&session.project, id)))
}

pub(crate) fn set_media_tags(session: &mut Session, args: SetMediaTagsArgs) -> ToolResult {
    if args.media_ids.is_empty() {
        return fail("media_ids must not be empty");
    }
    let media: Vec<vv_core::MediaId> = args
        .media_ids
        .iter()
        .map(|id| ids::media_id(&session.project, id))
        .collect::<Result<_>>()?;
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::SetMediaTags::new(media, args.tags.clone())),
    );
    Ok(ToolOutput::json(
        json!({ "media_ids": args.media_ids, "tags": args.tags }),
    ))
}

// --- Color, filters, canvas, blend, cutout, motion, voice ---

pub(crate) fn set_color_grade(session: &mut Session, args: SetColorGradeArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    one_step(session, timeline, Some(CommandLabel::ApplyPreset), |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            if args.clear {
                effects
                    .filters
                    .retain(|f| f.kind != FilterKind::ColorCorrection);
            } else {
                let idx = match effects
                    .filters
                    .iter()
                    .position(|f| f.kind == FilterKind::ColorCorrection)
                {
                    Some(i) => i,
                    None => {
                        effects
                            .filters
                            .push(ClipFilter::new(FilterKind::ColorCorrection));
                        effects.filters.len() - 1
                    }
                };
                let filter = &mut effects.filters[idx];
                filter.enabled = true;
                for (param, value) in [
                    (GradeParam::Temperature, args.temperature),
                    (GradeParam::Tint, args.tint),
                    (GradeParam::Brightness, args.brightness),
                    (GradeParam::Contrast, args.contrast),
                    (GradeParam::Saturation, args.saturation),
                    (GradeParam::Highlights, args.highlights),
                    (GradeParam::Shadows, args.shadows),
                    (GradeParam::Vignette, args.vignette),
                    (GradeParam::OffsetLuma, args.offset_luma),
                    (GradeParam::LutAmount, args.lut_amount),
                ] {
                    if let Some(v) = value {
                        let range = param.range();
                        filter.grade.track_mut(param).default =
                            v.clamp(*range.start(), *range.end());
                    }
                }
                if let Some(lut) = &args.lut {
                    filter.lut = if lut.trim().is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(lut))
                    };
                }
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
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn set_clip_filter(session: &mut Session, args: SetClipFilterArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let kind = match args.kind {
        BuiltinFilterKindArg::GaussianBlur => FilterKind::GaussianBlur,
        BuiltinFilterKindArg::BoxBlur => FilterKind::BoxBlur,
        BuiltinFilterKindArg::Exposure => FilterKind::Exposure,
        BuiltinFilterKindArg::DropShadow => FilterKind::DropShadow,
        BuiltinFilterKindArg::Colorize => FilterKind::Colorize,
        BuiltinFilterKindArg::ChromaKey => FilterKind::ChromaKey,
    };
    let color = args.color.map(rgba).transpose()?;
    one_step(session, timeline, Some(CommandLabel::ApplyPreset), |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            if args.remove {
                effects.filters.retain(|f| f.kind != kind);
            } else {
                let idx = match effects.filters.iter().position(|f| f.kind == kind) {
                    Some(i) => i,
                    None => {
                        effects.filters.push(ClipFilter::new(kind));
                        effects.filters.len() - 1
                    }
                };
                let f = &mut effects.filters[idx];
                if let Some(enabled) = args.enabled {
                    f.enabled = enabled;
                }
                if let Some(r) = args.radius {
                    f.radius = Keyframed::constant(r.max(0.0));
                }
                if let Some(a) = args.amount {
                    f.amount = Keyframed::constant(a);
                }
                if let Some(g) = args.grow {
                    f.grow = Keyframed::constant(g.max(0.0));
                }
                if let Some(o) = args.offset {
                    f.offset = o.map(Keyframed::constant);
                }
                if let Some(c) = color {
                    f.color = c;
                }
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
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

pub(crate) fn set_clip_canvas(session: &mut Session, args: SetClipCanvasArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let canvas = match args.mode {
        CanvasModeArg::None => None,
        CanvasModeArg::Blur => Some(Canvas::Blur {
            radius: args.radius.unwrap_or(40.0).max(0.0),
        }),
        CanvasModeArg::Color => Some(Canvas::Color(
            args.color.map(rgba).transpose()?.unwrap_or(Rgba::BLACK),
        )),
        CanvasModeArg::Image => {
            let path = args
                .path
                .as_deref()
                .filter(|p| !p.trim().is_empty())
                .ok_or_else(|| ToolError("`path` is required for canvas mode `image`".into()))?;
            Some(Canvas::Image(PathBuf::from(path)))
        }
    };
    one_step(session, timeline, None, |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            effects.canvas = canvas.clone();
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
    })
}

pub(crate) fn set_clip_blend_mode(session: &mut Session, args: SetClipBlendModeArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let mode = match args.blend_mode {
        BlendModeArg::Normal => BlendMode::Normal,
        BlendModeArg::Add => BlendMode::Add,
        BlendModeArg::Multiply => BlendMode::Multiply,
        BlendModeArg::Screen => BlendMode::Screen,
        BlendModeArg::Overlay => BlendMode::Overlay,
        BlendModeArg::Darken => BlendMode::Darken,
        BlendModeArg::Lighten => BlendMode::Lighten,
        BlendModeArg::ColorDodge => BlendMode::ColorDodge,
        BlendModeArg::ColorBurn => BlendMode::ColorBurn,
        BlendModeArg::HardLight => BlendMode::HardLight,
        BlendModeArg::SoftLight => BlendMode::SoftLight,
        BlendModeArg::Difference => BlendMode::Difference,
        BlendModeArg::Exclusion => BlendMode::Exclusion,
        BlendModeArg::Subtract => BlendMode::Subtract,
    };
    one_step(session, timeline, None, |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            effects.blend_mode = mode;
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
    })
}

pub(crate) fn set_clip_cutout(session: &mut Session, args: SetClipCutoutArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    one_step(session, timeline, None, |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            effects.remove_background = args.enabled;
            let mut cutout = if args.enabled {
                effects.cutout
            } else {
                CutoutSettings::default()
            };
            if let Some(t) = args.threshold {
                cutout.threshold = t.clamp(-100.0, 100.0);
            }
            if let Some(sf) = args.softness {
                cutout.softness = sf.clamp(0.0, 100.0);
            }
            if let Some(e) = args.expand {
                cutout.expand = e.clamp(-10.0, 10.0);
            }
            if let Some(inv) = args.invert {
                cutout.invert = inv;
            }
            effects.cutout = cutout;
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
    })
}

pub(crate) fn set_clip_motion(session: &mut Session, args: SetClipMotionArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Video)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    one_step(session, timeline, None, |s| {
        for &(track, id) in &refs {
            let mut effects = s.project.timelines[timeline]
                .clip(track, id)
                .expect("found above")
                .effects
                .clone();
            let mut motion: Motion = effects.motion.clone();
            if let Some(preset) = args.wiggle_preset {
                let seed = args.seed.unwrap_or(1);
                motion.wiggle = match preset {
                    WigglePresetArg::None => None,
                    WigglePresetArg::Handheld => Some(WigglePreset::Handheld.wiggle(seed)),
                    WigglePresetArg::Shake => Some(WigglePreset::Shake.wiggle(seed)),
                    WigglePresetArg::Earthquake => Some(WigglePreset::Earthquake.wiggle(seed)),
                    WigglePresetArg::Drift => Some(WigglePreset::Drift.wiggle(seed)),
                };
            }
            if args.position.is_some()
                || args.rotation.is_some()
                || args.zoom.is_some()
                || args.frequency.is_some()
                || args.cover.is_some()
            {
                let wiggle = motion.wiggle.get_or_insert_with(Default::default);
                if let Some(p) = args.position {
                    wiggle.position = p.max(0.0);
                }
                if let Some(r) = args.rotation {
                    wiggle.rotation = r.max(0.0);
                }
                if let Some(z) = args.zoom {
                    wiggle.zoom = z.max(0.0);
                }
                if let Some(f) = args.frequency {
                    wiggle.frequency = f.max(0.0);
                }
                if let Some(seed) = args.seed {
                    wiggle.seed = seed;
                }
                if let Some(cover) = args.cover {
                    wiggle.cover = cover;
                }
            }
            if let Some(pfps) = args.posterize_fps {
                motion.posterize_fps = (pfps > 0.0).then_some(pfps);
            }
            effects.motion = motion;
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
    })
}

pub(crate) fn set_clip_voice(session: &mut Session, args: SetClipVoiceArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let refs = ids::clip_refs(&session.project, timeline, &args.clip_ids)?;
    for &(track, _) in &refs {
        ensure_kind(&session.project, timeline, track, TrackKind::Audio)?;
        ensure_unlocked(&session.project, timeline, track)?;
    }
    let voice = match args.voice {
        VoiceEffectArg::None => None,
        VoiceEffectArg::Chipmunk => Some(VoiceEffect::Chipmunk),
        VoiceEffectArg::Deep => Some(VoiceEffect::Deep),
        VoiceEffectArg::Robot => Some(VoiceEffect::Robot),
        VoiceEffectArg::Echo => Some(VoiceEffect::Echo),
        VoiceEffectArg::Telephone => Some(VoiceEffect::Telephone),
        VoiceEffectArg::Megaphone => Some(VoiceEffect::Megaphone),
    };
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::SetClipsVoice::new(timeline, refs.clone(), voice)),
        );
        Ok(json!({ "clips": clips_json(&s.project, timeline, &refs) }))
    })
}

// --- Captions, SRT, and Discovery ---

pub(crate) fn get_captions(session: &Session, args: TimelineArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let tl = &session.project.timelines[timeline];
    let Some(captions) = session.project.captions.get(&timeline) else {
        return Ok(ToolOutput::json(json!({
            "has_captions": false,
            "template": null,
            "language": null,
            "linked": true,
            "words": [],
            "lines": [],
            "srt": vv_core::captions::clips_to_srt(tl),
            "txt": vv_core::captions::clips_to_txt(tl),
        })));
    };
    let lines: Vec<Value> = vv_core::captions::caption_lines(&captions.words)
        .into_iter()
        .enumerate()
        .map(|(idx, line)| {
            json!({
                "index": idx,
                "text": line.text,
                "start_ms": line.start_ms,
                "end_ms": line.end_ms,
                "words": [line.words.start, line.words.end],
            })
        })
        .collect();
    Ok(ToolOutput::json(json!({
        "has_captions": true,
        "template": captions.template,
        "language": captions.language,
        "linked": captions.linked,
        "words": captions.words,
        "lines": lines,
        "srt": vv_core::captions::to_srt(&captions.words),
        "txt": vv_core::captions::to_txt(&captions.words),
    })))
}

pub(crate) fn edit_caption_line(session: &mut Session, args: EditCaptionLineArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    if args.action == CaptionEditAction::SetLinked {
        let linked = args
            .linked
            .ok_or_else(|| ToolError("pass `linked`".into()))?;
        return one_step(session, timeline, Some(CommandLabel::LinkSubtitles), |s| {
            s.history.do_command(
                &mut s.project,
                Box::new(vv_core::captions::SetSubtitlesLinked::new(timeline, linked)),
            );
            Ok(json!({ "linked": linked }))
        });
    }
    let existing = session
        .project
        .captions
        .get(&timeline)
        .cloned()
        .ok_or_else(|| ToolError("no stored captions on this timeline".into()))?;
    let mut words = existing.words;
    match args.action {
        CaptionEditAction::SetText => {
            let idx = args
                .line_index
                .ok_or_else(|| ToolError("`line_index` is required".into()))?;
            let text = args
                .text
                .as_deref()
                .ok_or_else(|| ToolError("`text` is required".into()))?;
            let lines = vv_core::captions::caption_lines(&words);
            let line = lines.get(idx).ok_or_else(|| {
                ToolError(format!(
                    "line_index {idx} out of range ({} lines)",
                    lines.len()
                ))
            })?;
            vv_core::captions::set_line_text(&mut words, line.words.clone(), text);
        }
        CaptionEditAction::Retime => {
            let idx = args
                .line_index
                .ok_or_else(|| ToolError("`line_index` is required".into()))?;
            let start_ms = args
                .start_ms
                .ok_or_else(|| ToolError("`start_ms` is required".into()))?;
            let end_ms = args
                .end_ms
                .ok_or_else(|| ToolError("`end_ms` is required".into()))?;
            if end_ms <= start_ms {
                return fail("`end_ms` must be greater than `start_ms`");
            }
            let lines = vv_core::captions::caption_lines(&words);
            let line = lines.get(idx).ok_or_else(|| {
                ToolError(format!(
                    "line_index {idx} out of range ({} lines)",
                    lines.len()
                ))
            })?;
            vv_core::captions::retime_line(&mut words, line.words.clone(), start_ms, end_ms);
        }
        CaptionEditAction::Insert => {
            let text = args
                .text
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .ok_or_else(|| ToolError("`text` is required".into()))?;
            let start_ms = args
                .start_ms
                .ok_or_else(|| ToolError("`start_ms` is required".into()))?;
            let end_ms = args
                .end_ms
                .ok_or_else(|| ToolError("`end_ms` is required".into()))?;
            if end_ms <= start_ms {
                return fail("`end_ms` must be greater than `start_ms`");
            }
            vv_core::captions::insert_line(&mut words, start_ms, end_ms, text);
        }
        CaptionEditAction::SetLinked => unreachable!(),
    }
    let template_id = args
        .template_id
        .as_deref()
        .unwrap_or(if existing.template.is_empty() {
            vv_core::captions::DEFAULT_TEMPLATE
        } else {
            &existing.template
        });
    let template = resolve_subtitle_template(template_id)?;
    let target_track = resolve_subtitle_track(&session.project, timeline, args.track.as_deref())?;
    commit_captions(
        session,
        timeline,
        target_track,
        template,
        existing.language,
        words,
        args.linked.unwrap_or(existing.linked),
    )
}

fn parse_srt_timestamp(raw: &str) -> Option<u32> {
    let raw = raw.trim().replace(',', ".");
    let mut parts = raw.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let s_ms = parts.next()?;
    let (s, ms) = match s_ms.split_once('.') {
        Some((s, frac)) => {
            let mut frac = frac.to_owned();
            while frac.len() < 3 {
                frac.push('0');
            }
            (s.parse::<u32>().ok()?, frac[..3].parse::<u32>().ok()?)
        }
        None => (s_ms.parse::<u32>().ok()?, 0),
    };
    Some(h * 3_600_000 + m * 60_000 + s * 1000 + ms)
}

fn parse_srt_words(content: &str) -> Vec<vv_core::CaptionWord> {
    let mut words = Vec::new();
    for block in content.replace("\r\n", "\n").split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        let Some(time_idx) = lines.iter().position(|l| l.contains("-->")) else {
            continue;
        };
        let Some((from_s, to_s)) = lines[time_idx].split_once("-->") else {
            continue;
        };
        let (Some(start_ms), Some(end_ms)) =
            (parse_srt_timestamp(from_s), parse_srt_timestamp(to_s))
        else {
            continue;
        };
        let text = lines[time_idx + 1..].join(" ");
        if !text.trim().is_empty() {
            vv_core::captions::insert_line(&mut words, start_ms, end_ms.max(start_ms + 1), &text);
        }
    }
    words
}

pub(crate) fn import_srt(session: &mut Session, args: ImportSrtArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let content = match (args.srt, args.path) {
        (Some(text), _) => text,
        (None, Some(path)) => std::fs::read_to_string(&path)
            .map_err(|e| ToolError(format!("cannot read {path}: {e}")))?,
        (None, None) => return fail("pass `srt` text or `path` to an .srt file"),
    };
    let words = parse_srt_words(&content);
    if words.is_empty() {
        return fail("no valid SRT cues found");
    }
    let template_id = args
        .template_id
        .as_deref()
        .unwrap_or(vv_core::captions::DEFAULT_TEMPLATE);
    let template = resolve_subtitle_template(template_id)?;
    let target_track = resolve_subtitle_track(&session.project, timeline, args.track.as_deref())?;
    commit_captions(
        session,
        timeline,
        target_track,
        template,
        args.language.unwrap_or_default(),
        words,
        args.linked,
    )
}

pub(crate) fn export_srt(session: &Session, args: ExportSrtArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let tl = &session.project.timelines[timeline];
    let format = args.format.as_deref().unwrap_or("srt").to_lowercase();
    let text = match (format.as_str(), session.project.captions.get(&timeline)) {
        ("txt", Some(c)) => vv_core::captions::to_txt(&c.words),
        ("txt", None) => vv_core::captions::clips_to_txt(tl),
        ("srt", Some(c)) => vv_core::captions::to_srt(&c.words),
        ("srt", None) => vv_core::captions::clips_to_srt(tl),
        _ => {
            return fail(format!(
                "unknown format \"{format}\": expected `srt` or `txt`"
            ));
        }
    };
    if let Some(path) = &args.path {
        std::fs::write(path, &text).map_err(|e| ToolError(format!("cannot write {path}: {e}")))?;
    }
    Ok(ToolOutput::json(json!({
        "format": format,
        "path": args.path,
        "content": text,
    })))
}

pub(crate) fn list_subtitle_templates() -> ToolResult {
    let templates: Vec<Value> = vv_core::captions::TEMPLATES
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "category": format!("{:?}", t.category),
                "reveal": format!("{:?}", t.reveal()),
                "size_ratio": t.size_ratio(),
                "weight": t.weight(),
                "case": format!("{:?}", t.case()),
                "color": t.color(),
                "box_alpha": t.box_alpha(),
                "halo": t.halo(),
                "enter": t.enter_preset(),
            })
        })
        .collect();
    Ok(ToolOutput::json(json!({
        "default": vv_core::captions::DEFAULT_TEMPLATE,
        "templates": templates,
    })))
}

pub(crate) fn list_text_anim_presets() -> ToolResult {
    Ok(ToolOutput::json(json!({
        "enter": vv_core::text_anim_presets::IN_IDS,
        "exit": vv_core::text_anim_presets::out_ids(),
        "loop": vv_core::text_anim_presets::LOOP_IDS,
        "subtitle_in": ["sub_pop", "sub_fade", "sub_rise", "sub_slam", "sub_drop", "sub_typewriter"],
    })))
}

// --- Beat sync & Audio mixer effects ---

pub(crate) fn set_beat_markers(session: &mut Session, args: SetBeatMarkersArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let color = args.color.map(palette).unwrap_or(vv_core::ClipColor::Cyan);
    let note = args.note.unwrap_or_else(|| "Beat".into());
    one_step(session, timeline, None, |s| {
        let mut markers = if args.replace {
            vv_core::beat_sync::without_beats(&s.project.timelines[timeline])
        } else {
            s.project.timelines[timeline].markers.clone()
        };
        let mut added = Vec::new();
        for (i, &frame) in args.beats.iter().enumerate() {
            if frame < 0 {
                continue;
            }
            let id = s.project.timelines[timeline].alloc_marker_id();
            let marker = vv_core::Marker {
                id,
                start: frame,
                duration: 0,
                note: format!("{note} {}", i + 1),
                color,
                beat: true,
            };
            added.push(marker_json(&marker));
            markers.push(marker);
        }
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::beat_sync::SetMarkers::new(timeline, markers)),
        );
        Ok(json!({ "added_count": added.len(), "markers": added }))
    })
}

pub(crate) fn add_audio_effect(session: &mut Session, args: AddAudioEffectArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = mixer_channel(&session.project, timeline, &args.channel)?;
    let kind = match args.kind {
        AudioEffectKindArg::Mono => AudioEffectKind::Mono,
        AudioEffectKindArg::Normalize => {
            let mode = match args.normalize_mode.unwrap_or(NormalizeModeArg::Loudness) {
                NormalizeModeArg::SamplePeak => NormalizeMode::SamplePeak,
                NormalizeModeArg::TruePeak => NormalizeMode::TruePeak,
                NormalizeModeArg::Loudness => NormalizeMode::Loudness,
            };
            let target_db = args
                .target_db
                .unwrap_or(if mode == NormalizeMode::Loudness {
                    -14.0
                } else {
                    -1.0
                });
            AudioEffectKind::Normalize {
                target_db,
                mode,
                set_level: Default::default(),
            }
        }
        AudioEffectKindArg::Equalizer => AudioEffectKind::Equalizer(vv_core::Equalizer::DEFAULT),
        AudioEffectKindArg::Compressor => {
            AudioEffectKind::MultibandCompressor(vv_core::MultibandCompressor::DEFAULT)
        }
    };
    let mut effect = AudioEffect::new(kind);
    effect.enabled = args.enabled.unwrap_or(true);
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::AddAudioEffect::new(timeline, channel, effect)),
        );
        let strip = match channel {
            MixerChannel::Track(i) => &s.project.timelines[timeline].tracks[i].mix,
            MixerChannel::Master => &s.project.timelines[timeline].master,
        };
        Ok(json!({ "effects": strip.effects }))
    })
}

pub(crate) fn remove_audio_effect(
    session: &mut Session,
    args: RemoveAudioEffectArgs,
) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = mixer_channel(&session.project, timeline, &args.channel)?;
    let count = match channel {
        MixerChannel::Track(i) => session.project.timelines[timeline].tracks[i]
            .mix
            .effects
            .len(),
        MixerChannel::Master => session.project.timelines[timeline].master.effects.len(),
    };
    if args.index >= count {
        return fail(format!(
            "effect index {} out of range ({count})",
            args.index
        ));
    }
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::RemoveAudioEffect::new(
                timeline, channel, args.index,
            )),
        );
        let strip = match channel {
            MixerChannel::Track(i) => &s.project.timelines[timeline].tracks[i].mix,
            MixerChannel::Master => &s.project.timelines[timeline].master,
        };
        Ok(json!({ "effects": strip.effects }))
    })
}

pub(crate) fn move_audio_effect(session: &mut Session, args: MoveAudioEffectArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let channel = mixer_channel(&session.project, timeline, &args.channel)?;
    let count = match channel {
        MixerChannel::Track(i) => session.project.timelines[timeline].tracks[i]
            .mix
            .effects
            .len(),
        MixerChannel::Master => session.project.timelines[timeline].master.effects.len(),
    };
    if args.from >= count || args.to >= count {
        return fail(format!("effect indices must be below {count}"));
    }
    one_step(session, timeline, None, |s| {
        s.history.do_command(
            &mut s.project,
            Box::new(vv_core::MoveAudioEffect::new(
                timeline, channel, args.from, args.to,
            )),
        );
        let strip = match channel {
            MixerChannel::Track(i) => &s.project.timelines[timeline].tracks[i].mix,
            MixerChannel::Master => &s.project.timelines[timeline].master,
        };
        Ok(json!({ "effects": strip.effects }))
    })
}

pub(crate) fn enhance_voice(session: &mut Session, args: EnhanceVoiceArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let preset_name = args.preset.as_deref().unwrap_or("podcast");
    let Some(preset) = vv_core::VoiceEnhancePreset::parse(preset_name) else {
        return fail(format!(
            "unknown voice preset \"{preset_name}\" (use podcast, youtube, or clear_speech)"
        ));
    };
    let tracks: Vec<usize> = match args.track.as_deref() {
        Some(name) => vec![ids::track_index(&session.project, timeline, name)?],
        None => session.project.timelines[timeline]
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.kind == TrackKind::Audio || t.clips.iter().any(|c| c.embedded_audio))
            .map(|(i, _)| i)
            .collect(),
    };
    if tracks.is_empty() {
        return fail("no audio tracks (or video tracks with embedded audio) on this timeline");
    }
    let locked: Vec<usize> = tracks
        .iter()
        .copied()
        .filter(|&i| session.project.timelines[timeline].tracks[i].locked)
        .collect();
    if !locked.is_empty() {
        return fail(format!(
            "track {} is locked",
            crate::json::track_name(&session.project, timeline, locked[0])
        ));
    }
    let labels: Vec<String> = tracks
        .iter()
        .map(|&i| crate::json::track_name(&session.project, timeline, i))
        .collect();
    one_step(session, timeline, None, |s| {
        let chain = preset.effects();
        for &track in &tracks {
            let channel = MixerChannel::Track(track);
            for effect in &chain {
                let existing = s.project.timelines[timeline].tracks[track]
                    .mix
                    .effects
                    .iter()
                    .position(|e| {
                        std::mem::discriminant(&e.kind) == std::mem::discriminant(&effect.kind)
                    });
                match existing {
                    Some(index) => s.history.do_command(
                        &mut s.project,
                        Box::new(vv_core::SetAudioEffect::new(
                            timeline,
                            channel,
                            index,
                            effect.clone(),
                            CommandLabel::EditAudioEffect,
                        )),
                    ),
                    None => s.history.do_command(
                        &mut s.project,
                        Box::new(vv_core::AddAudioEffect::new(
                            timeline,
                            channel,
                            effect.clone(),
                        )),
                    ),
                }
            }
        }
        Ok(json!({
            "preset": preset.id(),
            "target_lufs": preset.target_lufs(),
            "tracks": labels,
            "effects_applied": chain.len(),
        }))
    })
}
