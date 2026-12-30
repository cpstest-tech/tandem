use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vv_core::{Rational, Timeline, Track, TrackKind};
use vv_session::{JobId, OtioMerged, Session, SessionEvent};

use crate::ids::{self, key_to_string};
use crate::json::*;
use crate::tools::*;
use crate::{edit_tools, media_tools};

pub enum Dispatch {
    Handled(ToolResult),
    /// Waits for background work: the host feeds every `SessionEvent` to
    /// `Pending::resolve` until it returns the result.
    Deferred(Pending),
}

pub enum Pending {
    Import {
        job: JobId,
        paths: Vec<PathBuf>,
    },
    Otio {
        job: JobId,
        reuse_existing_media: bool,
    },
    /// Work on a thread of its own: the host checks it with `poll`.
    Worker(std::sync::mpsc::Receiver<ToolResult>),
    /// Whisper transcription that commits captions once done.
    Captions {
        timeline: vv_core::TimelineId,
        target_track: Option<usize>,
        template: &'static vv_core::SubtitleTemplate,
        linked: bool,
        rx: std::sync::mpsc::Receiver<Result<vv_session::transcript::Transcript, ToolError>>,
    },
}

impl Pending {
    /// The result of a `Worker`, once there.
    pub fn poll(&self) -> Option<ToolResult> {
        let Pending::Worker(result) = self else {
            return None;
        };
        match result.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err(ToolError("the work failed unexpectedly".into())))
            }
        }
    }

    pub fn poll_with_session(&self, session: &mut Session) -> Option<ToolResult> {
        match self {
            Pending::Worker(_) => self.poll(),
            Pending::Captions {
                timeline,
                target_track,
                template,
                linked,
                rx,
            } => match rx.try_recv() {
                Ok(Ok(found)) => {
                    let words: Vec<vv_core::CaptionWord> = found
                        .words
                        .into_iter()
                        .map(|w| vv_core::CaptionWord {
                            text: w.text,
                            start_ms: w.start_ms,
                            end_ms: w.end_ms.max(w.start_ms),
                        })
                        .collect();
                    Some(edit_tools::commit_captions(
                        session,
                        *timeline,
                        *target_track,
                        template,
                        found.language,
                        words,
                        *linked,
                    ))
                }
                Ok(Err(e)) => Some(Err(e)),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(ToolError(
                    "caption transcription failed unexpectedly".into(),
                ))),
            },
            _ => None,
        }
    }

    pub fn resolve(&self, session: &mut Session, event: &SessionEvent) -> Option<ToolResult> {
        match (self, event) {
            (
                Pending::Import { job, paths },
                SessionEvent::ImportFinished {
                    job: finished,
                    errors,
                    ..
                },
            ) if job == finished => {
                // Files already in the pool are reported too: the agent
                // needs their ids either way.
                let media: Vec<Value> = paths
                    .iter()
                    .filter_map(|path| session.media_with_path(path))
                    .map(|id| media_json(&session.project, id))
                    .collect();
                Some(Ok(ToolOutput::json(
                    json!({ "media": media, "errors": errors }),
                )))
            }
            (Pending::Otio { job, .. }, SessionEvent::OtioImported { job: done, result })
                if job == done =>
            {
                Some(Ok(ToolOutput::json(otio_json(session, result))))
            }
            (
                Pending::Otio {
                    job,
                    reuse_existing_media,
                },
                SessionEvent::OtioNeedsDecision { job: waiting },
            ) if job == waiting => {
                // Resolved by the `OtioImported` this produces.
                session.finish_otio_import(Some(*reuse_existing_media));
                None
            }
            (Pending::Otio { job, .. }, SessionEvent::OtioFailed { job: failed, error })
                if job == failed =>
            {
                Some(Err(ToolError(format!("OTIO import failed: {error}"))))
            }
            (Pending::Otio { job, .. }, SessionEvent::OtioCancelled { job: dropped })
                if job == dropped =>
            {
                Some(Err(ToolError("the OTIO import was cancelled".into())))
            }
            _ => None,
        }
    }
}

pub fn dispatch(session: &mut Session, call: ToolCall) -> Dispatch {
    match call {
        ToolCall::ImportMedia(args) => import_media(session, args),
        ToolCall::ImportOtio(args) => import_otio(session, args),
        ToolCall::RenderFrame(args) => media_tools::render_frame(session, args),
        ToolCall::GetAudioLevels(args) => media_tools::audio_levels(session, args),
        ToolCall::MeasureLoudness(args) => media_tools::measure_loudness(session, args),
        ToolCall::Transcribe(args) => media_tools::transcribe(session, args),
        ToolCall::AnalyzeReference(args) => media_tools::analyze_reference(session, args),
        ToolCall::GenerateCaptions(args) => media_tools::generate_captions(session, args),
        ToolCall::RenderMediaFrame(args) => media_tools::render_media_frame(session, args),
        ToolCall::DetectSilences(args) => media_tools::detect_silences(session, args),
        call => Dispatch::Handled(run(session, call)),
    }
}

fn run(session: &mut Session, call: ToolCall) -> ToolResult {
    match call {
        ToolCall::GetProject => Ok(ToolOutput::json(project_json(session))),
        ToolCall::ListAssets => {
            let library = vv_render::assets::library();
            let assets: Vec<_> = vv_render::assets::AssetKind::ALL
                .into_iter()
                .flat_map(|kind| {
                    library.of_kind(kind).map(move |asset| {
                        json!({
                            "id": asset.id,
                            "kind": kind.folder(),
                            "name": asset.name.get("en"),
                            "category": asset.category,
                            "default_secs": asset.default_secs,
                            "params": asset.params.iter().map(|param| json!({
                                "id": param.id,
                                "name": param.name.get("en"),
                                "min": param.min,
                                "max": param.max,
                                "default": param.default,
                            })).collect::<Vec<_>>(),
                        })
                    })
                })
                .collect();
            Ok(ToolOutput::json(json!({ "assets": assets })))
        }
        ToolCall::GetTimeline(args) => {
            let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
            Ok(ToolOutput::json(timeline_detail_json(session, timeline)))
        }
        ToolCall::GetClip(args) => {
            let project = &session.project;
            let timeline = ids::timeline_id(project, &args.timeline_id)?;
            let (track, id) = ids::clip_ref(project, timeline, &args.clip_id)?;
            let clip = project.timelines[timeline]
                .clip(track, id)
                .expect("found above");
            Ok(ToolOutput::json(clip_detail_json(
                project, timeline, track, clip,
            )))
        }
        ToolCall::NewProject => {
            session.new_project();
            Ok(ToolOutput::json(project_json(session)))
        }
        ToolCall::OpenProject(args) => {
            session
                .open(Path::new(&args.path))
                .map_err(|e| ToolError(format!("cannot open {}: {e}", args.path)))?;
            Ok(ToolOutput::json(project_json(session)))
        }
        ToolCall::SaveProject(args) => {
            let path = match (args.path, session.path()) {
                (Some(path), _) => PathBuf::from(path),
                (None, Some(current)) => current.to_path_buf(),
                (None, None) => {
                    return Err(ToolError("the project has no file yet: pass `path`".into()));
                }
            };
            session
                .save_to(&path)
                .map_err(|e| ToolError(format!("cannot save to {}: {e}", path.display())))?;
            Ok(ToolOutput::json(json!({ "path": path })))
        }
        ToolCall::ExportOtio(args) => {
            let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
            let path = PathBuf::from(&args.path);
            let measure = |title: &vv_core::TitleParams| vv_render::text::title_metrics(title);
            vv_core::export_otio(&session.project, timeline, &path, Some(&measure))
                .map_err(|e| ToolError(format!("cannot export OTIO to {}: {e}", path.display())))?;
            Ok(ToolOutput::json(json!({ "path": path })))
        }
        ToolCall::CreateTimeline(args) => create_timeline(session, args),
        ToolCall::RenameTimeline(args) => rename_timeline(session, args),
        ToolCall::DuplicateTimeline(args) => duplicate_timeline(session, args),
        ToolCall::AddTrack(args) => edit_tools::add_track(session, args),
        ToolCall::SetTrack(args) => edit_tools::set_track(session, args),
        ToolCall::SetMixer(args) => edit_tools::set_mixer(session, args),
        ToolCall::SetMixerEffects(args) => edit_tools::set_mixer_effects(session, args),
        ToolCall::InsertClip(args) => edit_tools::insert_clip(session, args),
        ToolCall::Split(args) => edit_tools::split(session, args),
        ToolCall::DeleteClips(args) => edit_tools::delete_clips(session, args),
        ToolCall::DeleteRanges(args) => edit_tools::delete_ranges(session, args),
        ToolCall::MoveClips(args) => edit_tools::move_clips(session, args),
        ToolCall::TrimClip(args) => edit_tools::trim_clip(session, args),
        ToolCall::SetClipSpeed(args) => edit_tools::set_clip_speed(session, args),
        ToolCall::FreezeClips(args) => edit_tools::freeze_clips(session, args),
        ToolCall::SetKeyframe(args) => edit_tools::set_keyframe(session, args),
        ToolCall::RemoveKeyframe(args) => edit_tools::remove_keyframe(session, args),
        ToolCall::MoveKeyframe(args) => edit_tools::move_keyframe(session, args),
        ToolCall::SetKeyframeInterpolation(args) => {
            edit_tools::set_keyframe_interpolation(session, args)
        }
        ToolCall::MakeCompound(args) => edit_tools::make_compound(session, args),
        ToolCall::UngroupCompound(args) => edit_tools::ungroup_compound(session, args),
        ToolCall::SetClipEffects(args) => edit_tools::set_clip_effects(session, args),
        ToolCall::SetCrossTransition(args) => edit_tools::set_cross_transition(session, args),
        ToolCall::SetClipProperties(args) => edit_tools::set_clip_properties(session, args),
        ToolCall::AddTitle(args) => edit_tools::add_title(session, args),
        ToolCall::AddSolidColor(args) => edit_tools::add_solid_color(session, args),
        ToolCall::AddAdjustmentClip(args) => edit_tools::add_adjustment_clip(session, args),
        ToolCall::LinkClips(args) => edit_tools::link_clips(session, args),
        ToolCall::UnlinkClips(args) => edit_tools::unlink_clips(session, args),
        ToolCall::AddMarker(args) => edit_tools::add_marker(session, args),
        ToolCall::EditMarker(args) => edit_tools::edit_marker(session, args),
        ToolCall::DeleteMarker(args) => edit_tools::delete_marker(session, args),
        ToolCall::GetMarkers(args) => edit_tools::get_markers(session, args),
        ToolCall::SetClipColor(args) => edit_tools::set_clip_color(session, args),
        ToolCall::SetClipMasks(args) => edit_tools::set_clip_masks(session, args),
        ToolCall::SetTransition(args) => edit_tools::set_transition(session, args),
        ToolCall::ApplySubtitleTemplate(args) => edit_tools::apply_subtitle_template(session, args),
        ToolCall::ApplyFilter(args) => edit_tools::apply_filter(session, args),
        ToolCall::SetTitleStyle(args) => edit_tools::set_title_style(session, args),
        ToolCall::BatchEdit(args) => {
            #[allow(clippy::result_large_err)]
            let mut reject = |_: &mut Session, call: ToolCall| Err(call);
            edit_tools::batch_edit(session, args, &mut reject)
        }
        ToolCall::SlipClips(args) => crate::extra_tools::slip_clips(session, args),
        ToolCall::ReplaceClipMedia(args) => crate::extra_tools::replace_clip_media(session, args),
        ToolCall::CloseAllGaps(args) => crate::extra_tools::close_all_gaps(session, args),
        ToolCall::SetClipsReversed(args) => crate::extra_tools::set_clips_reversed(session, args),
        ToolCall::RemoveTrack(args) => crate::extra_tools::remove_track(session, args),
        ToolCall::SetTimelineSettings(args) => {
            crate::extra_tools::set_timeline_settings(session, args)
        }
        ToolCall::CopyClipAttributes(args) => {
            crate::extra_tools::copy_clip_attributes(session, args)
        }
        ToolCall::GetHistory => crate::extra_tools::get_history(session),
        ToolCall::CreateFolder(args) => crate::extra_tools::create_folder(session, args),
        ToolCall::RenameFolder(args) => crate::extra_tools::rename_folder(session, args),
        ToolCall::MoveFolder(args) => crate::extra_tools::move_folder(session, args),
        ToolCall::DeleteFolder(args) => crate::extra_tools::delete_folder(session, args),
        ToolCall::MoveMediaToFolder(args) => {
            crate::extra_tools::move_media_to_folder(session, args)
        }
        ToolCall::RemoveMedia(args) => crate::extra_tools::remove_media(session, args),
        ToolCall::RelinkMedia(args) => crate::extra_tools::relink_media(session, args),
        ToolCall::SetMediaTags(args) => crate::extra_tools::set_media_tags(session, args),
        ToolCall::SetColorGrade(args) => crate::extra_tools::set_color_grade(session, args),
        ToolCall::SetClipFilter(args) => crate::extra_tools::set_clip_filter(session, args),
        ToolCall::SetClipCanvas(args) => crate::extra_tools::set_clip_canvas(session, args),
        ToolCall::SetClipBlendMode(args) => crate::extra_tools::set_clip_blend_mode(session, args),
        ToolCall::SetClipCutout(args) => crate::extra_tools::set_clip_cutout(session, args),
        ToolCall::SetClipMotion(args) => crate::extra_tools::set_clip_motion(session, args),
        ToolCall::SetClipVoice(args) => crate::extra_tools::set_clip_voice(session, args),
        ToolCall::GetCaptions(args) => crate::extra_tools::get_captions(session, args),
        ToolCall::EditCaptionLine(args) => crate::extra_tools::edit_caption_line(session, args),
        ToolCall::ImportSrt(args) => crate::extra_tools::import_srt(session, args),
        ToolCall::ExportSrt(args) => crate::extra_tools::export_srt(session, args),
        ToolCall::ListSubtitleTemplates => crate::extra_tools::list_subtitle_templates(),
        ToolCall::ListTextAnimPresets => crate::extra_tools::list_text_anim_presets(),
        ToolCall::SetBeatMarkers(args) => crate::extra_tools::set_beat_markers(session, args),
        ToolCall::AddAudioEffect(args) => crate::extra_tools::add_audio_effect(session, args),
        ToolCall::RemoveAudioEffect(args) => crate::extra_tools::remove_audio_effect(session, args),
        ToolCall::MoveAudioEffect(args) => crate::extra_tools::move_audio_effect(session, args),
        ToolCall::EnhanceVoice(args) => crate::extra_tools::enhance_voice(session, args),
        ToolCall::Export(args) => media_tools::export(session, args),
        ToolCall::ExportStatus(args) => media_tools::export_status(session, args),
        ToolCall::CancelExport(args) => media_tools::cancel_export(session, args),
        ToolCall::Undo => {
            let position = session.history.position();
            let Some(label) = position
                .checked_sub(1)
                .and_then(|last| session.history.labels().nth(last))
            else {
                return Err(ToolError("nothing to undo".into()));
            };
            session.history.undo(&mut session.project);
            Ok(ToolOutput::json(json!({ "undone": format!("{label:?}") })))
        }
        ToolCall::Redo => {
            let position = session.history.position();
            let Some(label) = session.history.labels().nth(position) else {
                return Err(ToolError("nothing to redo".into()));
            };
            session.history.redo(&mut session.project);
            Ok(ToolOutput::json(json!({ "redone": format!("{label:?}") })))
        }
        ToolCall::GetState
        | ToolCall::ScreenshotUi
        | ToolCall::SetActiveTimeline(_)
        | ToolCall::SetPlayhead(_)
        | ToolCall::SetPlayback(_)
        | ToolCall::StartAiClips(_)
        | ToolCall::GetAiClips
        | ToolCall::SelectAiClips(_)
        | ToolCall::ListStickers(_)
        | ToolCall::InsertSticker(_)
        | ToolCall::InsertAiClips(_) => Err(ToolError(
            "only available when attached to the Tandem window (tandem mcp --attach)".into(),
        )),
        ToolCall::ListLibrary(_)
        | ToolCall::InsertLibraryItem(_)
        | ToolCall::GenerateInfographic(_)
        | ToolCall::ListInfographics(_)
        | ToolCall::RenderInfographicTsx(_)
        | ToolCall::ReviseInfographic(_)
        | ToolCall::CancelInfographic(_)
        | ToolCall::DeleteInfographic(_)
        | ToolCall::CheckSafeZones(_)
        | ToolCall::ListExportPresets
        | ToolCall::ListStylePacks
        | ToolCall::ApplyStylePack(_)
        | ToolCall::PlanBroll(_)
        | ToolCall::MagicEdit(_) => Err(ToolError(
            "only available through the Tandem binary (tandem mcp)".into(),
        )),
        ToolCall::ImportMedia(_)
        | ToolCall::ImportOtio(_)
        | ToolCall::RenderFrame(_)
        | ToolCall::GetAudioLevels(_)
        | ToolCall::MeasureLoudness(_)
        | ToolCall::Transcribe(_)
        | ToolCall::AnalyzeReference(_)
        | ToolCall::GenerateCaptions(_)
        | ToolCall::RenderMediaFrame(_)
        | ToolCall::DetectSilences(_) => Err(ToolError("deferred call run as immediate".into())),
    }
}

fn import_media(session: &mut Session, args: ImportMediaArgs) -> Dispatch {
    if args.paths.is_empty() {
        return Dispatch::Handled(Err(ToolError("no paths given".into())));
    }
    let paths: Vec<PathBuf> = args.paths.iter().map(PathBuf::from).collect();
    let job = session.import_media(paths.clone());
    Dispatch::Deferred(Pending::Import { job, paths })
}

fn import_otio(session: &mut Session, args: ImportOtioArgs) -> Dispatch {
    match session.import_otio(Path::new(&args.path)) {
        Some(job) => Dispatch::Deferred(Pending::Otio {
            job,
            reuse_existing_media: args.reuse_existing_media,
        }),
        None => Dispatch::Handled(Err(ToolError(
            "another OTIO import is still running".into(),
        ))),
    }
}

fn otio_json(session: &Session, result: &OtioMerged) -> Value {
    let project = &session.project;
    json!({
        "timelines": result.timelines.iter().map(|&id| timeline_json(session, id)).collect::<Vec<_>>(),
        "added_media": result.added_media.iter().map(|&id| media_json(project, id)).collect::<Vec<_>>(),
        "folder": result.folder.map(key_to_string),
        "warnings": result.warnings.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>(),
    })
}

fn create_timeline(session: &mut Session, args: CreateTimelineArgs) -> ToolResult {
    let mut fps = Rational::new(25, 1);
    let mut resolution = (1920, 1080);
    if let Some(media) = &args.from_media {
        let meta = &session.project.media_pool[ids::media_id(&session.project, media)?].meta;
        fps = meta.fps;
        if meta.has_video {
            resolution = (meta.width, meta.height);
        }
    }
    if let Some([num, den]) = args.fps {
        if num <= 0 || den <= 0 {
            return Err(ToolError(format!("invalid fps {num}/{den}")));
        }
        fps = Rational::new(num, den);
    }
    if let Some([width, height]) = args.resolution {
        if width == 0 || height == 0 {
            return Err(ToolError(format!("invalid resolution {width}x{height}")));
        }
        resolution = (width, height);
    }
    let id = session.create_timeline(Timeline {
        name: args.name,
        fps,
        resolution,
        tracks: vec![Track::new(TrackKind::Video), Track::new(TrackKind::Audio)],
        markers: Vec::new(),
        master: Default::default(),
    });
    Ok(ToolOutput::json(timeline_json(session, id)))
}

fn rename_timeline(session: &mut Session, args: RenameTimelineArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let name = args.name.trim();
    if name.is_empty() {
        return Err(ToolError("timeline name must not be empty".into()));
    }
    let media = session
        .project
        .media_pool
        .iter()
        .find_map(|(id, item)| (item.compound == Some(timeline)).then_some(id))
        .ok_or_else(|| ToolError("timeline has no media pool entry".into()))?;
    session.history.do_command(
        &mut session.project,
        Box::new(vv_core::RenameTimeline::new(media, name.into())),
    );
    Ok(ToolOutput::json(timeline_json(session, timeline)))
}

fn duplicate_timeline(session: &mut Session, args: RenameTimelineArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    ids::check_revision(session, timeline, args.if_revision.as_deref())?;
    let name = args.name.trim();
    if name.is_empty() {
        return Err(ToolError("timeline name must not be empty".into()));
    }
    let source = session
        .project
        .media_pool
        .iter()
        .find_map(|(id, item)| (item.compound == Some(timeline)).then_some(id))
        .ok_or_else(|| ToolError("timeline has no media pool entry".into()))?;
    let (media, command) =
        vv_core::pool::duplicate_timeline(&mut session.project, source, name.into())
            .ok_or_else(|| ToolError("cannot duplicate timeline".into()))?;
    session
        .history
        .do_command(&mut session.project, Box::new(command));
    let new_timeline = session.project.media_pool[media]
        .compound
        .ok_or_else(|| ToolError("duplicated timeline is missing".into()))?;
    Ok(ToolOutput::json(timeline_json(session, new_timeline)))
}

#[cfg(test)]
#[path = "tests/dispatch.rs"]
pub(crate) mod tests;
