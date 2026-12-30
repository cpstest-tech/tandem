//! App-owned MCP tool handlers shared by headless `tandem mcp` and GUI
//! `tandem mcp --attach`: user library access and Remotion infographics.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vv_core::edit::{self, MediaInsert, TargetTracks};
use vv_core::{CommandLabel, FrameIdx, MediaItem, TimelineId, TrackKind};
use vv_mcp::{
    ApplyStylePackArgs, CheckSafeZonesArgs, Dispatch, EnhanceVoiceArgs, GenerateInfographicArgs,
    InfographicPlacementArg, InfographicProviderArg, InsertLibraryItemArgs, JobArgs,
    ListInfographicsArgs, ListLibraryArgs, ListStickersArgs, MagicEditArgs, PlanBrollArgs,
    RenderInfographicTsxArgs, ReviseInfographicArgs, ToolCall, ToolError, ToolOutput, ToolResult,
};
use vv_session::Session;

use crate::ai_sequence::{
    self, Composition, Limits, Placement, Provider, Queue, Request, Stage, Store,
};
use crate::library::{Asset, Library};
use crate::settings::Settings;

type Result<T> = std::result::Result<T, ToolError>;

fn fail<T>(msg: impl Into<String>) -> Result<T> {
    Err(ToolError(msg.into()))
}

#[allow(clippy::result_large_err)]
pub(crate) fn handle(
    session: &mut Session,
    settings: &Settings,
    call: ToolCall,
) -> std::result::Result<Dispatch, ToolCall> {
    match call {
        ToolCall::ListLibrary(args) => Ok(Dispatch::Handled(list_library(args))),
        ToolCall::InsertLibraryItem(args) => {
            Ok(Dispatch::Handled(insert_library_item(session, args)))
        }
        ToolCall::ListInfographics(args) => Ok(Dispatch::Handled(list_infographics(
            session, settings, args,
        ))),
        ToolCall::GenerateInfographic(args) => Ok(Dispatch::Handled(generate_infographic(
            session, settings, args,
        ))),
        ToolCall::RenderInfographicTsx(args) => Ok(Dispatch::Handled(render_infographic_tsx(
            session, settings, args,
        ))),
        ToolCall::ListStickers(args) => Ok(Dispatch::Handled(list_stickers(args))),
        ToolCall::ReviseInfographic(args) => Ok(Dispatch::Handled(revise_infographic(
            session, settings, args,
        ))),
        ToolCall::CancelInfographic(args) => {
            Ok(Dispatch::Handled(cancel_infographic(session, args)))
        }
        ToolCall::DeleteInfographic(args) => {
            Ok(Dispatch::Handled(delete_infographic(session, args)))
        }
        ToolCall::CheckSafeZones(args) => Ok(Dispatch::Handled(check_safe_zones(session, args))),
        ToolCall::ListExportPresets => Ok(Dispatch::Handled(list_export_presets())),
        ToolCall::ListStylePacks => Ok(Dispatch::Handled(list_style_packs())),
        ToolCall::ApplyStylePack(args) => Ok(Dispatch::Handled(apply_style_pack(session, args))),
        ToolCall::PlanBroll(args) => Ok(Dispatch::Handled(plan_broll(session, args))),
        ToolCall::MagicEdit(args) => Ok(Dispatch::Handled(magic_edit(session, args))),
        other => Err(other),
    }
}

fn open_library() -> Result<Library> {
    let root = Library::default_root()
        .ok_or_else(|| ToolError("cannot determine user library directory".into()))?;
    Ok(Library::open(root))
}

fn folder_matches(folder_id: Option<&str>, folder_name: Option<&str>, category: &str) -> bool {
    let cat = category.trim().to_lowercase();
    if cat.is_empty() {
        return true;
    }
    let id = folder_id.unwrap_or_default().to_lowercase();
    let name = folder_name.unwrap_or_default().to_lowercase();
    if id == cat || name == cat || id.contains(&cat) || name.contains(&cat) {
        return true;
    }
    match cat.as_str() {
        "music" | "musica" => id == "ribbon-audio-music",
        "sfx" | "sound" | "sounds" | "effetti" => id == "ribbon-audio-sfx",
        "sticker" | "stickers" => id == "ribbon-sticker-catalog",
        _ => false,
    }
}

fn asset_kind(item: &MediaItem) -> &'static str {
    if item.compound.is_some() {
        "timeline"
    } else if item.meta.is_image() {
        "image"
    } else if item.meta.has_video {
        "video"
    } else {
        "audio"
    }
}

fn asset_json(asset: &Asset, lib: &Library) -> Value {
    let folder_name = asset
        .folder
        .as_deref()
        .and_then(|fid| lib.folders.iter().find(|f| f.id == fid))
        .map(|f| f.name.clone());
    let mut obj = json!({
        "id": asset.id,
        "name": asset.name,
        "folder": asset.folder,
        "folder_name": folder_name,
        "offline": asset.is_offline(),
    });
    if let Some(item) = asset.item() {
        let meta = &item.meta;
        obj["kind"] = json!(asset_kind(item));
        obj["path"] = json!(item.path);
        obj["duration_frames"] = json!(meta.duration_frames);
        obj["duration_secs"] = json!(meta.duration_frames as f64 / meta.fps.as_f64().max(1e-9));
        obj["fps"] =
            json!({ "num": meta.fps.num, "den": meta.fps.den, "value": meta.fps.as_f64() });
        obj["audio_streams"] = json!(if meta.has_audio {
            meta.audio_stream_count()
        } else {
            0
        });
        if meta.has_video {
            obj["resolution"] = json!([meta.width, meta.height]);
        }
    }
    obj
}

fn list_library(args: ListLibraryArgs) -> ToolResult {
    let lib = open_library()?;
    let query = args
        .query
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let matches: Vec<&Asset> = lib
        .assets
        .iter()
        .filter(|asset| {
            let folder_name = asset
                .folder
                .as_deref()
                .and_then(|fid| lib.folders.iter().find(|f| f.id == fid))
                .map(|f| f.name.as_str());
            if let Some(cat) = args.category.as_deref()
                && !folder_matches(asset.folder.as_deref(), folder_name, cat)
            {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            asset.name.to_lowercase().contains(&query)
                || asset.id.to_lowercase().contains(&query)
                || asset
                    .item()
                    .and_then(|i| i.path.file_name())
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_lowercase().contains(&query))
                || folder_name.is_some_and(|n| n.to_lowercase().contains(&query))
        })
        .collect();
    let total = matches.len();
    let limit = args.limit.unwrap_or(100).min(500);
    let items: Vec<Value> = matches
        .into_iter()
        .skip(args.offset)
        .take(limit)
        .map(|a| asset_json(a, &lib))
        .collect();
    let folders: Vec<Value> = lib
        .folders
        .iter()
        .map(|f| json!({ "id": f.id, "name": f.name, "parent": f.parent }))
        .collect();
    Ok(ToolOutput::json(json!({
        "folders": folders,
        "items": items,
        "total": total,
    })))
}

fn find_library_asset<'a>(lib: &'a Library, args: &InsertLibraryItemArgs) -> Result<&'a Asset> {
    if let Some(id) = args
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return lib
            .assets
            .iter()
            .find(|a| a.id == id)
            .ok_or_else(|| ToolError(format!("unknown library item id \"{id}\"")));
    }
    let query = args
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ToolError("pass `item_id` or `query`".into()))?
        .to_lowercase();
    let matches: Vec<&Asset> = lib
        .assets
        .iter()
        .filter(|asset| {
            let folder_name = asset
                .folder
                .as_deref()
                .and_then(|fid| lib.folders.iter().find(|f| f.id == fid))
                .map(|f| f.name.as_str());
            if let Some(cat) = args.category.as_deref()
                && !folder_matches(asset.folder.as_deref(), folder_name, cat)
            {
                return false;
            }
            asset.name.to_lowercase().contains(&query) || asset.id.to_lowercase().contains(&query)
        })
        .collect();
    match matches.len() {
        0 => fail(format!("no library item matches \"{query}\"")),
        1 => Ok(matches[0]),
        _ => {
            if let Some(exact) = matches
                .iter()
                .copied()
                .find(|a| a.name.eq_ignore_ascii_case(&query))
            {
                Ok(exact)
            } else {
                Ok(matches[0])
            }
        }
    }
}

fn resolve_track_index(
    project: &vv_core::Project,
    timeline: TimelineId,
    name: &str,
    expected: TrackKind,
) -> Result<usize> {
    let name = name.trim();
    let bad = || {
        ToolError(format!(
            "no track \"{name}\": tracks are named V1, V2, ..., A1, A2, ..."
        ))
    };
    let kind = match name.chars().next().map(|c| c.to_ascii_uppercase()) {
        Some('V') => TrackKind::Video,
        Some('A') => TrackKind::Audio,
        _ => return Err(bad()),
    };
    let number: usize = name[1..].parse().map_err(|_| bad())?;
    let index = project.timelines[timeline]
        .track_of_kind_numbered(kind, number)
        .ok_or_else(bad)?;
    if kind != expected {
        return fail(format!(
            "track {name} is not a {} track",
            match expected {
                TrackKind::Video => "video",
                TrackKind::Audio => "audio",
            }
        ));
    }
    if project.timelines[timeline].tracks[index].locked {
        return fail(format!("track {name} is locked"));
    }
    Ok(index)
}

fn ensure_media_in_pool(
    session: &mut Session,
    path: &Path,
    fallback: Option<&MediaItem>,
) -> Result<vv_core::MediaId> {
    if let Some(existing) = session.media_with_path(path) {
        return Ok(existing);
    }
    let meta = match vv_media::probe_media(path) {
        Ok(m) => m,
        Err(e) => match fallback {
            Some(item) => item.meta.clone(),
            None => return fail(format!("cannot probe {}: {e}", path.display())),
        },
    };
    let content_hash = vv_media::content_fingerprint(path)
        .unwrap_or_else(|_| fallback.map_or(0, |item| item.content_hash));
    let item = MediaItem {
        path: path.to_path_buf(),
        meta,
        content_hash,
        compound: None,
        folder: None,
    };
    Ok(session.project.media_pool.insert(item))
}

fn insert_media_on_timeline(
    session: &mut Session,
    timeline: TimelineId,
    media_id: vv_core::MediaId,
    at: FrameIdx,
    source_in: Option<i64>,
    source_out: Option<i64>,
    video_track: Option<&str>,
    audio_track: Option<&str>,
    want_video: bool,
    want_audio: bool,
) -> Result<Value> {
    if at < 0 {
        return fail("`at` must not be negative");
    }
    let meta = &session.project.media_pool[media_id].meta;
    let default_out = if meta.is_image() {
        (meta.fps.as_f64() * 5.0).round() as FrameIdx
    } else {
        meta.duration_frames
    };
    let src_in = source_in.unwrap_or(0);
    let src_out = source_out.unwrap_or(default_out);
    if src_in < 0 || src_in >= src_out {
        return fail(format!("empty source range {src_in}..{src_out}"));
    }
    if !meta.is_image() && src_out > meta.duration_frames {
        return fail(format!(
            "source_out {src_out} is past the end of the media ({} frames)",
            meta.duration_frames
        ));
    }
    let video = want_video && meta.has_video;
    let audio = want_audio && meta.has_audio;
    if !video && !audio {
        return fail("nothing to insert: no video or audio selected from this media");
    }
    let vtrack = match (video_track, video) {
        (Some(name), true) => Some(resolve_track_index(
            &session.project,
            timeline,
            name,
            TrackKind::Video,
        )?),
        _ => None,
    };
    let atrack = match (audio_track, audio) {
        (Some(name), true) => Some(resolve_track_index(
            &session.project,
            timeline,
            name,
            TrackKind::Audio,
        )?),
        _ => None,
    };
    let tl = &session.project.timelines[timeline];
    let vtrack = match (
        video,
        vtrack,
        tl.first_unlocked_track_index(TrackKind::Video),
    ) {
        (false, _, _) => None,
        (true, Some(idx), _) | (true, None, Some(idx)) => Some(idx),
        (true, None, None) => Some(edit::add_track(
            &mut session.project,
            &mut session.history,
            timeline,
            TrackKind::Video,
        )),
    };
    let has_audio_track = session.project.timelines[timeline]
        .first_unlocked_track_index(TrackKind::Audio)
        .is_some();
    let extra_audio = match (audio, atrack, has_audio_track) {
        (true, Some(idx), _) => Some(idx),
        (true, None, false) => Some(edit::add_track(
            &mut session.project,
            &mut session.history,
            timeline,
            TrackKind::Audio,
        )),
        _ => None,
    };
    let refs = edit::insert_media(
        &mut session.project,
        &mut session.history,
        timeline,
        MediaInsert {
            media_id,
            source_in: src_in,
            source_out: src_out,
            video,
            audio,
        },
        at,
        TargetTracks {
            video: vtrack,
            extra_audio,
        },
    )
    .unwrap_or_default();
    let clips: Vec<Value> = refs
        .iter()
        .filter_map(|&(track, id)| {
            let clip = session.project.timelines[timeline].clip(track, id)?;
            let prefix = match session.project.timelines[timeline].tracks[track].kind {
                TrackKind::Video => "V",
                TrackKind::Audio => "A",
            };
            let tname = format!(
                "{prefix}{}",
                session.project.timelines[timeline].track_number(track)
            );
            Some(json!({
                "id": id.0.to_string(),
                "track": tname,
                "start": clip.timeline_start,
                "end": clip.timeline_end(),
                "length": clip.timeline_len,
                "source_in": clip.source_in(),
                "source_out": clip.source_out(),
            }))
        })
        .collect();
    Ok(json!({ "clips": clips }))
}

fn check_revision(session: &Session, timeline: TimelineId, expected: Option<&str>) -> Result<()> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let current = session.timeline_revision(timeline);
    if expected.trim() != current {
        return fail(format!(
            "the timeline changed since you read it (revision {expected}, now {current}): read it again with get_timeline before editing"
        ));
    }
    Ok(())
}

fn insert_library_item(session: &mut Session, args: InsertLibraryItemArgs) -> ToolResult {
    let timeline = vv_mcp::parse_timeline_id(&session.project, &args.timeline_id)?;
    check_revision(session, timeline, args.if_revision.as_deref())?;
    let lib = open_library()?;
    let asset = find_library_asset(&lib, &args)?;
    let stored = asset.item().ok_or_else(|| {
        ToolError(format!(
            "library asset \"{}\" has no media item",
            asset.name
        ))
    })?;
    let path = stored.path.clone();
    if !path.is_file() {
        return fail(format!(
            "library asset \"{}\" is offline: {}",
            asset.name,
            path.display()
        ));
    }
    let item_info = asset_json(asset, &lib);
    let before = session.history.position();
    let mark = session.history.begin_group();
    let res = (|| -> Result<Value> {
        let media_id = ensure_media_in_pool(session, &path, Some(stored))?;
        let mut val = insert_media_on_timeline(
            session,
            timeline,
            media_id,
            args.at,
            args.source_in,
            args.source_out,
            args.video_track.as_deref(),
            args.audio_track.as_deref(),
            args.video,
            args.audio,
        )?;
        val["item"] = item_info;
        val["media_id"] = json!(vv_core::Id::raw(media_id).to_string());
        Ok(val)
    })();
    session
        .history
        .end_group_as(mark, CommandLabel::InsertClips);
    match res {
        Ok(mut val) => {
            session.sync_timeline_media(timeline);
            val["revision"] = json!(session.timeline_revision(timeline));
            Ok(ToolOutput::json(val))
        }
        Err(e) => {
            if session.history.position() > before {
                session.history.undo(&mut session.project);
            }
            Err(e)
        }
    }
}

fn project_file_for_ai(session: &Session) -> Result<PathBuf> {
    if let Some(path) = session.path() {
        return Ok(path.to_path_buf());
    }
    let base = Library::default_root()
        .and_then(|r| r.parent().map(Path::to_path_buf))
        .ok_or_else(|| ToolError("cannot determine data directory for AI sequences".into()))?;
    let dir = base.join("ai-sequences-scratch");
    std::fs::create_dir_all(&dir).map_err(|e| ToolError(e.to_string()))?;
    Ok(dir.join("project.vvproj"))
}

fn job_output_file(store: &Store, job: &ai_sequence::Job) -> Option<PathBuf> {
    let dir = store.directory(&job.id).ok()?;
    let name = if job.request.composition.transparent {
        "result.mov"
    } else {
        "result.mp4"
    };
    let path = dir.join(name);
    path.is_file().then_some(path)
}

fn job_json(store: &Store, job: &ai_sequence::Job, include_source: bool) -> Value {
    let output_path = job_output_file(store, job);
    let mut obj = json!({
        "id": job.id,
        "title": job.title,
        "stage": format!("{:?}", job.stage),
        "prompt": job.request.prompt,
        "style": job.request.style,
        "placement": job.request.placement,
        "transparent": job.request.composition.transparent,
        "composition": job.request.composition,
        "provider": job.request.provider.id(),
        "model": job.request.model,
        "attempt": job.attempt,
        "imported": job.imported,
        "output_path": output_path,
        "error": job.error,
    });
    if include_source {
        obj["source"] = json!(job.source);
    }
    obj
}

fn list_infographics(
    session: &Session,
    settings: &Settings,
    args: ListInfographicsArgs,
) -> ToolResult {
    let project_file = project_file_for_ai(session)?;
    let dir = ai_sequence::portable::directory(&project_file);
    let runtime = ai_sequence::setup::discover(&settings.ai_runtime);
    let runtime_info = json!({
        "runtime_ready": runtime.is_some(),
        "runtime_directory": runtime.as_ref().map(|r| &r.directory),
    });
    if !dir.is_dir() {
        return Ok(ToolOutput::json(json!({
            "jobs": [],
            "runtime_ready": runtime_info["runtime_ready"],
            "runtime_directory": runtime_info["runtime_directory"],
        })));
    }
    let store = Store::new(&dir).map_err(ToolError)?;
    let jobs: Vec<Value> = if let Some(id) = args.job_id.as_deref() {
        let job = store.load(id).map_err(ToolError)?;
        vec![job_json(&store, &job, args.include_source)]
    } else {
        store
            .list()
            .into_iter()
            .map(|j| job_json(&store, &j, args.include_source))
            .collect()
    };
    Ok(ToolOutput::json(json!({
        "jobs": jobs,
        "runtime_ready": runtime_info["runtime_ready"],
        "runtime_directory": runtime_info["runtime_directory"],
    })))
}

fn resolve_composition(
    session: &Session,
    timeline: Option<TimelineId>,
    width: Option<u32>,
    height: Option<u32>,
    fps: Option<f64>,
    duration_secs: Option<f64>,
    default_secs: f64,
    frames: Option<u32>,
    transparent: bool,
) -> Result<Composition> {
    let tl = timeline.map(|id| &session.project.timelines[id]);
    let w = width.unwrap_or_else(|| tl.map_or(1080, |t| t.resolution.0));
    let h = height.unwrap_or_else(|| tl.map_or(1920, |t| t.resolution.1));
    let f = fps.unwrap_or_else(|| tl.map_or(30.0, |t| t.fps.as_f64()));
    let frame_count = match frames {
        Some(n) => n,
        None => (duration_secs.unwrap_or(default_secs) * f).round().max(1.0) as u32,
    };
    let comp = Composition {
        width: w,
        height: h,
        fps: f,
        frames: frame_count,
        transparent,
    };
    comp.validate().map_err(ToolError)?;
    Ok(comp)
}

fn caption_context(
    session: &Session,
    timeline: Option<TimelineId>,
    at: i64,
    comp: &Composition,
) -> String {
    let Some(tl_id) = timeline else {
        return String::new();
    };
    let Some(captions) = session.project.captions.get(&tl_id) else {
        return String::new();
    };
    let fps = session.project.timelines[tl_id].fps.as_f64().max(1e-9);
    let start_ms = (at.max(0) as f64 / fps * 1000.0).round() as u32;
    let span_ms = (f64::from(comp.frames) / comp.fps.max(1e-9) * 1000.0).round() as u32;
    let end_ms = start_ms.saturating_add(span_ms);
    let words: Vec<Value> = captions
        .words
        .iter()
        .filter(|w| w.end_ms > start_ms && w.start_ms < end_ms)
        .map(|w| {
            json!({
                "start_ms": w.start_ms.saturating_sub(start_ms),
                "end_ms": w.end_ms.saturating_sub(start_ms),
                "text": w.text,
            })
        })
        .collect();
    if words.is_empty() {
        String::new()
    } else {
        serde_json::to_string(&words).unwrap_or_default()
    }
}

fn insert_rendered_media(
    session: &mut Session,
    timeline: TimelineId,
    file: &Path,
    at: FrameIdx,
    video_track: Option<&str>,
) -> Result<(vv_core::MediaId, Value)> {
    let before = session.history.position();
    let mark = session.history.begin_group();
    let res = (|| -> Result<(vv_core::MediaId, Value)> {
        let media_id = ensure_media_in_pool(session, file, None)?;
        let val = insert_media_on_timeline(
            session,
            timeline,
            media_id,
            at,
            None,
            None,
            video_track,
            None,
            true,
            false,
        )?;
        Ok((media_id, val))
    })();
    session
        .history
        .end_group_as(mark, CommandLabel::InsertClips);
    match res {
        Ok(ok) => {
            session.sync_timeline_media(timeline);
            Ok(ok)
        }
        Err(e) => {
            if session.history.position() > before {
                session.history.undo(&mut session.project);
            }
            Err(e)
        }
    }
}

fn generate_infographic(
    session: &mut Session,
    settings: &Settings,
    args: GenerateInfographicArgs,
) -> ToolResult {
    let runtime = ai_sequence::setup::discover(&settings.ai_runtime)
        .ok_or_else(|| ToolError("local Remotion runtime is not installed or configured".into()))?;
    let timeline = args
        .timeline_id
        .as_deref()
        .map(|id| vv_mcp::parse_timeline_id(&session.project, id))
        .transpose()?;
    let should_insert = args.insert.unwrap_or(timeline.is_some());
    if should_insert && timeline.is_none() {
        return fail("`insert: true` requires `timeline_id`");
    }
    let at = args.at.unwrap_or(0);
    let placement = match args.placement {
        Some(InfographicPlacementArg::Fullscreen) => Placement::Fullscreen,
        Some(InfographicPlacementArg::Pill) => Placement::Pill,
        Some(InfographicPlacementArg::AboveHead) => Placement::AboveHead,
        Some(InfographicPlacementArg::Side) => Placement::Side,
        None => {
            if args.transparent {
                Placement::Pill
            } else {
                Placement::Fullscreen
            }
        }
    };
    let composition = resolve_composition(
        session,
        timeline,
        args.width,
        args.height,
        args.fps,
        args.duration_secs,
        4.0,
        args.frames,
        args.transparent || placement.is_overlay(),
    )?;
    let provider = match args.provider {
        Some(InfographicProviderArg::Codex) => Provider::Codex,
        Some(InfographicProviderArg::Claude) => Provider::Claude,
        Some(InfographicProviderArg::OpenCode) => Provider::OpenCode,
        Some(InfographicProviderArg::Antigravity) => Provider::Antigravity,
        Some(InfographicProviderArg::Gemini) => Provider::Gemini,
        None => settings.ai_provider,
    };
    let model = args
        .model
        .filter(|m| !m.trim().is_empty())
        .or_else(|| settings.ai_provider_models.get(provider.id()).cloned())
        .unwrap_or_else(|| {
            if provider == settings.ai_provider {
                settings.ai_model.clone()
            } else {
                String::new()
            }
        });
    let context = args
        .context
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| caption_context(session, timeline, at, &composition));
    let request = Request {
        prompt: args.prompt,
        context,
        style: args.style.unwrap_or_default(),
        placement,
        media: Vec::new(),
        material: Vec::new(),
        ask_material: false,
        render_only: false,
        provider,
        api_access: settings.sequence_api_access(),
        model,
        composition,
        limits: settings.ai_limits.clone(),
        parent: None,
        reuse_session: true,
        insert: should_insert,
        auto_duration: args.auto_duration,
        light_3d: args.light_3d,
        accent_color: args.accent_color.unwrap_or_default(),
        timeline: timeline.map(vv_core::Id::raw),
        anchor_clip: None,
        anchor_details: None,
        anchor_offset: 0,
        start: at,
    };
    let project_file = project_file_for_ai(session)?;
    let mut queue = Queue::open(&project_file).map_err(ToolError)?;
    let job_id = queue.submit(request, runtime).map_err(ToolError)?;
    let store = Store::new(&ai_sequence::portable::directory(&project_file)).map_err(ToolError)?;
    if !args.wait {
        let job = store.load(&job_id).map_err(ToolError)?;
        return Ok(ToolOutput::json(job_json(&store, &job, false)));
    }
    let deadline = Instant::now()
        + Duration::from_secs(
            u64::from(settings.ai_limits.max_attempts)
                * (settings.ai_limits.provider_timeout_secs
                    + settings.ai_limits.render_timeout_secs)
                + 60,
        );
    loop {
        let finished = queue.poll();
        if let Some(job) = finished.into_iter().find(|j| j.id == job_id) {
            if job.stage != Stage::Completed {
                return fail(
                    job.error
                        .unwrap_or_else(|| format!("infographic ended in stage {:?}", job.stage)),
                );
            }
            let mut val = job_json(&store, &job, false);
            if should_insert
                && let Some(tl) = timeline
                && let Some(out_path) = job_output_file(&store, &job)
            {
                let (media_id, inserted) =
                    insert_rendered_media(session, tl, &out_path, at, args.video_track.as_deref())?;
                session.history.do_command(
                    &mut session.project,
                    Box::new(vv_core::SetAiSequence::new(media_id, job_id.clone())),
                );
                let _ = queue.mark_imported(&job_id);
                val["imported"] = json!(true);
                val["media_id"] = json!(vv_core::Id::raw(media_id).to_string());
                val["clips"] = inserted["clips"].clone();
                val["revision"] = json!(session.timeline_revision(tl));
            }
            return Ok(ToolOutput::json(val));
        }
        if Instant::now() >= deadline {
            queue.cancel(&job_id);
            return fail("generate_infographic timed out");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn render_infographic_tsx(
    session: &mut Session,
    settings: &Settings,
    args: RenderInfographicTsxArgs,
) -> ToolResult {
    if args.source.trim().is_empty() {
        return fail("`source` TSX must not be empty");
    }
    let runtime = ai_sequence::setup::discover(&settings.ai_runtime)
        .ok_or_else(|| ToolError("local Remotion runtime is not installed or configured".into()))?;
    let timeline = args
        .timeline_id
        .as_deref()
        .map(|id| vv_mcp::parse_timeline_id(&session.project, id))
        .transpose()?;
    let should_insert = args.insert.unwrap_or(timeline.is_some());
    if should_insert && timeline.is_none() {
        return fail("`insert: true` requires `timeline_id`");
    }
    let at = args.at.unwrap_or(0);
    let composition = resolve_composition(
        session,
        timeline,
        args.width,
        args.height,
        args.fps,
        args.duration_secs,
        3.0,
        args.frames,
        args.transparent,
    )?;
    let request = Request {
        prompt: args
            .prompt
            .filter(|p| !p.trim().is_empty())
            .unwrap_or_else(|| "Direct TSX render".into()),
        context: String::new(),
        style: String::new(),
        placement: if args.transparent {
            Placement::Pill
        } else {
            Placement::Fullscreen
        },
        media: Vec::new(),
        material: Vec::new(),
        ask_material: false,
        render_only: false,
        provider: settings.ai_provider,
        api_access: settings.sequence_api_access(),
        model: "direct-tsx".into(),
        composition,
        limits: Limits::default(),
        parent: None,
        reuse_session: false,
        insert: should_insert,
        auto_duration: false,
        light_3d: false,
        accent_color: String::new(),
        timeline: timeline.map(vv_core::Id::raw),
        anchor_clip: None,
        anchor_details: None,
        anchor_offset: 0,
        start: at,
    };
    let project_file = project_file_for_ai(session)?;
    let store = Store::new(&ai_sequence::portable::directory(&project_file)).map_err(ToolError)?;
    let mut job = store.create(request).map_err(ToolError)?;
    let dir = store.directory(&job.id).map_err(ToolError)?;
    let cancel = AtomicBool::new(false);
    job.source = Some(args.source);
    job.attempt = 1;
    let rendered = (|| -> std::result::Result<PathBuf, String> {
        ai_sequence::render::preflight(&runtime, &cancel)?;
        ai_sequence::render::prepare(&job, &dir)?;
        if args.validate {
            job.stage = Stage::Validating;
            let _ = store.save(&job);
            ai_sequence::render::run(&runtime, &job, &dir, true, &cancel)?;
        }
        job.stage = Stage::Rendering;
        let _ = store.save(&job);
        ai_sequence::render::run(&runtime, &job, &dir, false, &cancel)
    })();
    let out_path = match rendered {
        Ok(path) => {
            job.stage = Stage::Completed;
            job.error = None;
            store.save(&job).map_err(ToolError)?;
            path
        }
        Err(error) => {
            ai_sequence::render::discard_partial(&dir);
            job.stage = Stage::Failed;
            job.error = Some(error.clone());
            let _ = store.save(&job);
            return fail(error);
        }
    };
    let final_path = if let Some(dest) = args.output_path.as_deref() {
        let dest = PathBuf::from(dest);
        if let Some(parent) = dest.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| ToolError(e.to_string()))?;
        }
        std::fs::copy(&out_path, &dest)
            .map_err(|e| ToolError(format!("cannot copy to {}: {e}", dest.display())))?;
        dest
    } else {
        out_path
    };
    let mut val = job_json(&store, &job, false);
    val["output_path"] = json!(final_path);
    if should_insert && let Some(tl) = timeline {
        let (media_id, inserted) =
            insert_rendered_media(session, tl, &final_path, at, args.video_track.as_deref())?;
        session.history.do_command(
            &mut session.project,
            Box::new(vv_core::SetAiSequence::new(media_id, job.id.clone())),
        );
        job.imported = true;
        let _ = store.save(&job);
        val["imported"] = json!(true);
        val["media_id"] = json!(vv_core::Id::raw(media_id).to_string());
        val["clips"] = inserted["clips"].clone();
        val["revision"] = json!(session.timeline_revision(tl));
    }
    Ok(ToolOutput::json(val))
}

fn list_stickers(args: ListStickersArgs) -> ToolResult {
    let query = args.query.as_deref().unwrap_or_default().to_lowercase();
    let matches: Vec<_> = crate::stickers::all()
        .iter()
        .filter(|sticker| {
            args.category
                .as_deref()
                .is_none_or(|category| sticker.category.id() == category)
        })
        .filter(|sticker| {
            query.is_empty()
                || sticker.name.to_lowercase().contains(&query)
                || sticker.id.contains(&query)
        })
        .collect();
    let total = matches.len();
    let stickers: Vec<_> = matches
        .into_iter()
        .skip(args.offset)
        .take(args.limit.unwrap_or(100).min(500))
        .map(|sticker| {
            json!({
                "id": sticker.id,
                "name": sticker.name,
                "category": sticker.category.id(),
                "animated": sticker.animated,
            })
        })
        .collect();
    Ok(ToolOutput::json(json!({
        "stickers": stickers,
        "total": total,
    })))
}

fn revise_infographic(
    session: &mut Session,
    settings: &Settings,
    args: ReviseInfographicArgs,
) -> ToolResult {
    let runtime = ai_sequence::setup::discover(&settings.ai_runtime)
        .ok_or_else(|| ToolError("local Remotion runtime is not installed or configured".into()))?;
    let project_file = project_file_for_ai(session)?;
    let store = Store::new(&ai_sequence::portable::directory(&project_file)).map_err(ToolError)?;
    let parent = store.load(&args.parent_job_id).map_err(ToolError)?;
    if parent.stage != Stage::Completed {
        return fail("only completed infographic jobs can be revised");
    }
    let timeline = args
        .timeline_id
        .as_deref()
        .map(|id| vv_mcp::parse_timeline_id(&session.project, id))
        .transpose()?;
    let should_insert = args.insert.unwrap_or(timeline.is_some());
    let at = args.at.unwrap_or(parent.request.start);
    let mut request = parent.request.clone();
    request.prompt = args.prompt;
    request.parent = Some(args.parent_job_id.clone());
    request.render_only = false;
    request.insert = should_insert;
    request.api_access = settings.sequence_api_access();
    if let Some(style) = args.style {
        request.style = style;
    }
    if let Some(accent) = args.accent_color {
        request.accent_color = accent;
    }
    if let Some(tl) = timeline {
        request.timeline = Some(vv_core::Id::raw(tl));
    }
    let mut queue = Queue::open(&project_file).map_err(ToolError)?;
    let job_id = queue.submit(request, runtime).map_err(ToolError)?;
    if !args.wait {
        let job = store.load(&job_id).map_err(ToolError)?;
        return Ok(ToolOutput::json(job_json(&store, &job, false)));
    }
    let deadline = Instant::now()
        + Duration::from_secs(
            u64::from(settings.ai_limits.max_attempts)
                * (settings.ai_limits.provider_timeout_secs
                    + settings.ai_limits.render_timeout_secs)
                + 60,
        );
    loop {
        if let Some(job) = queue.poll().into_iter().find(|j| j.id == job_id) {
            if job.stage != Stage::Completed {
                return fail(
                    job.error
                        .unwrap_or_else(|| format!("infographic ended in stage {:?}", job.stage)),
                );
            }
            let mut val = job_json(&store, &job, false);
            if should_insert
                && let Some(tl) = timeline
                && let Some(out_path) = job_output_file(&store, &job)
            {
                let (media_id, inserted) =
                    insert_rendered_media(session, tl, &out_path, at, args.video_track.as_deref())?;
                session.history.do_command(
                    &mut session.project,
                    Box::new(vv_core::SetAiSequence::new(media_id, job_id.clone())),
                );
                let _ = queue.mark_imported(&job_id);
                val["imported"] = json!(true);
                val["media_id"] = json!(vv_core::Id::raw(media_id).to_string());
                val["clips"] = inserted["clips"].clone();
                val["revision"] = json!(session.timeline_revision(tl));
            }
            return Ok(ToolOutput::json(val));
        }
        if Instant::now() >= deadline {
            queue.cancel(&job_id);
            return fail("revise_infographic timed out");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn cancel_infographic(session: &Session, args: JobArgs) -> ToolResult {
    let project_file = project_file_for_ai(session)?;
    let store = Store::new(&ai_sequence::portable::directory(&project_file)).map_err(ToolError)?;
    let dir = store.directory(&args.job_id).map_err(ToolError)?;
    if !dir.is_dir() {
        return fail(format!("unknown infographic job \"{}\"", args.job_id));
    }
    let _ = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("cancel.requested"));
    Ok(ToolOutput::json(json!({ "cancelling": args.job_id })))
}

fn delete_infographic(session: &Session, args: JobArgs) -> ToolResult {
    let project_file = project_file_for_ai(session)?;
    let store = Store::new(&ai_sequence::portable::directory(&project_file)).map_err(ToolError)?;
    let dir = store.directory(&args.job_id).map_err(ToolError)?;
    if !dir.is_dir() {
        return fail(format!("unknown infographic job \"{}\"", args.job_id));
    }
    std::fs::remove_dir_all(&dir).map_err(|e| ToolError(e.to_string()))?;
    Ok(ToolOutput::json(json!({ "deleted": args.job_id })))
}

fn check_safe_zones(session: &Session, args: CheckSafeZonesArgs) -> ToolResult {
    let timeline_id = vv_mcp::parse_timeline_id(&session.project, &args.timeline_id)?;
    let timeline = &session.project.timelines[timeline_id];
    let (w, h) = (timeline.resolution.0 as f32, timeline.resolution.1 as f32);
    let data: Value = serde_json::from_str(include_str!("../assets/safe_zones.json"))
        .map_err(|e| ToolError(e.to_string()))?;
    let platforms = data["platforms"].as_array().cloned().unwrap_or_default();
    let mut warnings = Vec::new();
    for (ti, track) in timeline.tracks.iter().enumerate() {
        if track.kind != TrackKind::Video {
            continue;
        }
        for clip in &track.clips {
            let Some(title) = &clip.effects.title else {
                continue;
            };
            // Convert center-origin Y-up pixels to top-left percent (0..100).
            let px = ((w * 0.5 + title.position[0]) / w.max(1.0)) * 100.0;
            let py = ((h * 0.5 - title.position[1]) / h.max(1.0)) * 100.0;
            for plat in &platforms {
                let pid = plat["id"].as_str().unwrap_or_default();
                if args
                    .platform
                    .as_deref()
                    .is_some_and(|filter| !filter.eq_ignore_ascii_case(pid))
                {
                    continue;
                }
                for zone in plat["zones"].as_array().into_iter().flatten() {
                    let zx = zone["x"].as_f64().unwrap_or(0.0) as f32;
                    let zy = zone["y"].as_f64().unwrap_or(0.0) as f32;
                    let zw = zone["w"].as_f64().unwrap_or(0.0) as f32;
                    let zh = zone["h"].as_f64().unwrap_or(0.0) as f32;
                    if px >= zx && px <= zx + zw && py >= zy && py <= zy + zh {
                        warnings.push(json!({
                            "clip_id": clip.id.0.to_string(),
                            "track": format!("V{}", timeline.track_number(ti)),
                            "text": title.content.default,
                            "platform": pid,
                            "zone": zone["kind"],
                            "position_pct": [px, py],
                        }));
                    }
                }
            }
        }
    }
    Ok(ToolOutput::json(json!({
        "resolution": [timeline.resolution.0, timeline.resolution.1],
        "ok": warnings.is_empty(),
        "warnings": warnings,
    })))
}

fn list_export_presets() -> ToolResult {
    let presets: Vec<Value> = crate::export_plan::PLATFORM_PRESETS
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "label": p.label,
                "resolution": if p.audio_only { Value::Null } else { json!([p.width, p.height]) },
                "fps": if p.audio_only { Value::Null } else { json!(p.fps) },
                "video_mbps": if p.audio_only { Value::Null } else { json!(p.video_mbps) },
                "target_lufs": p.target_lufs,
                "audio_only": p.audio_only,
                "safe_zone": p.safe_zone,
            })
        })
        .collect();
    Ok(ToolOutput::json(json!({ "presets": presets })))
}

fn all_style_packs() -> Vec<vv_core::style_pack::StylePack> {
    let mut packs = crate::style_packs::builtin_packs();
    if let Some(dir) = crate::library::Library::default_root()
        .and_then(|r| r.parent().map(|p| p.join("style-packs")))
        && let Ok(read) = std::fs::read_dir(dir)
    {
        for path in read.filter_map(|e| e.ok().map(|e| e.path())) {
            if path.extension().is_some_and(|e| e == "json")
                && let Ok(bytes) = std::fs::read(&path)
                && let Ok(pack) = vv_core::style_pack::parse(&bytes)
                && !packs.iter().any(|p| p.id == pack.id)
            {
                packs.push(pack);
            }
        }
    }
    packs
}

fn list_style_packs() -> ToolResult {
    let packs: Vec<Value> = all_style_packs()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "description": p.description,
                "builtin": p.id.starts_with("builtin."),
                "subtitles": p.subtitles.map(|s| s.template),
                "transition": p.transition.map(|t| json!({ "asset": t.asset, "seconds": t.seconds })),
                "safe_zone": p.safe_zone.map(|s| s.platform),
                "has_intro": p.intro.is_some(),
                "has_outro": p.outro.is_some(),
            })
        })
        .collect();
    Ok(ToolOutput::json(json!({ "packs": packs })))
}

fn apply_style_pack_inner(
    session: &mut Session,
    timeline_id: TimelineId,
    pack_id: &str,
) -> Result<Value> {
    let packs = all_style_packs();
    let Some(pack) = packs.iter().find(|p| p.id == pack_id) else {
        return fail(format!("unknown style pack \"{pack_id}\""));
    };
    let mut report = serde_json::Map::new();
    let group = session.history.begin_group();
    if let Some(sub) = &pack.subtitles {
        let sub_locked = session.project.timelines[timeline_id]
            .tracks
            .iter()
            .any(|t| t.subtitles && t.locked);
        if sub_locked {
            report.insert(
                "subtitles".into(),
                json!("skipped (subtitle track is locked)"),
            );
        } else if let Some(existing) = session.project.captions.get(&timeline_id).cloned() {
            if let Some(tpl) = vv_core::SubtitleTemplate::find(&sub.template) {
                let mut updated = existing;
                updated.template = sub.template.clone();
                let clips = vv_core::captions::build_clips(
                    &mut session.project,
                    timeline_id,
                    &updated.words,
                    tpl,
                );
                session.history.do_command(
                    &mut session.project,
                    Box::new(vv_core::SetCaptions::new(timeline_id, Some(updated), clips)),
                );
                report.insert(
                    "subtitles".into(),
                    json!(format!("applied {}", sub.template)),
                );
            } else {
                report.insert(
                    "subtitles".into(),
                    json!(format!("skipped unknown {}", sub.template)),
                );
            }
        } else {
            report.insert("subtitles".into(), json!("skipped (no captions yet)"));
        }
    }
    if let Some(tr) = &pack.transition {
        let library = vv_render::assets::library();
        let mut added = 0usize;
        if let Some(asset) = library.get(&tr.asset) {
            let pairs: Vec<(usize, vv_core::ClipId, vv_core::ClipId)> = {
                let tl = &session.project.timelines[timeline_id];
                vv_core::fx::adjacent_pairs(tl)
                    .into_iter()
                    .filter(|&(ti, l, r)| {
                        let t = &tl.tracks[ti];
                        t.main
                            && !t.locked
                            && !t
                                .crossings
                                .iter()
                                .any(|c| c.left_clip == l || c.right_clip == r)
                            && t.clip(l)
                                .is_some_and(|c| c.effects.transition_out.is_none())
                            && t.clip(r).is_some_and(|c| c.effects.transition_in.is_none())
                    })
                    .collect()
            };
            for (ti, left, right) in pairs {
                if vv_core::fx::apply_asset_transition(
                    &mut session.project,
                    &mut session.history,
                    timeline_id,
                    ti,
                    (left, right),
                    vv_core::AssetFx::new(asset.id.clone(), asset.default_params()),
                    tr.seconds,
                ) {
                    added += 1;
                }
            }
        }
        report.insert("transitions_added".into(), json!(added));
    }
    if let Some(anim) = &pack.animations {
        let mut clip_updates = Vec::new();
        let mut title_updates = Vec::new();
        let tl = &session.project.timelines[timeline_id];
        for (ti, track) in tl.tracks.iter().enumerate() {
            if track.kind != TrackKind::Video || track.subtitles || track.effects || track.locked {
                continue;
            }
            for clip in &track.clips {
                match &clip.source {
                    vv_core::ClipSource::Text => {
                        let Some(title) = &clip.effects.title else {
                            continue;
                        };
                        let mut next = title.clone();
                        if next.anim.enter.is_none() {
                            next.anim.enter = anim
                                .text_in
                                .as_deref()
                                .and_then(vv_core::text_anim_presets::in_preset);
                        }
                        if next.anim.exit.is_none() {
                            next.anim.exit = anim
                                .text_out
                                .as_deref()
                                .and_then(vv_core::text_anim_presets::out_preset);
                        }
                        if next != *title {
                            title_updates.push((ti, clip.id, next));
                        }
                    }
                    vv_core::ClipSource::Media(media)
                        if session
                            .project
                            .media_pool
                            .get(*media)
                            .is_some_and(|m| m.meta.has_video) =>
                    {
                        let mut next = clip.effects.animations.clone();
                        if next.in_asset.is_none()
                            && next.entrance.is_none()
                            && let Some(id) = &anim.clip_in
                        {
                            next.in_asset = Some(id.clone());
                            next.in_seconds = anim.clip_in_secs;
                        }
                        if next.out_asset.is_none()
                            && next.exit.is_none()
                            && let Some(id) = &anim.clip_out
                        {
                            next.out_asset = Some(id.clone());
                            next.out_seconds = anim.clip_out_secs;
                        }
                        if next != clip.effects.animations {
                            clip_updates.push((ti, clip.id, next));
                        }
                    }
                    _ => {}
                }
            }
        }
        let count = clip_updates.len() + title_updates.len();
        for (ti, cid, next) in clip_updates {
            session.history.do_command(
                &mut session.project,
                Box::new(vv_core::SetClipValue::new(
                    timeline_id,
                    ti,
                    cid,
                    CommandLabel::Transform,
                    next,
                    |c| &mut c.effects.animations,
                )),
            );
        }
        for (ti, cid, title) in title_updates {
            session.history.do_command(
                &mut session.project,
                Box::new(vv_core::set_clip_title(timeline_id, ti, cid, title)),
            );
        }
        report.insert("clips_animated".into(), json!(count));
    }
    if let Some(sz) = &pack.safe_zone {
        report.insert("recommended_safe_zone".into(), json!(sz.platform));
    }
    let end = session.project.timelines[timeline_id].total_frames();
    for (label, bumper, at_end) in [("intro", &pack.intro, false), ("outro", &pack.outro, true)] {
        let Some(bumper) = bumper else {
            continue;
        };
        if end <= 0 {
            report.insert(label.into(), json!("skipped (empty timeline)"));
            continue;
        }
        let Some(def) = crate::text_templates::find(&bumper.template) else {
            report.insert(
                label.into(),
                json!(format!("skipped unknown template {}", bumper.template)),
            );
            continue;
        };
        let tl = &session.project.timelines[timeline_id];
        let (fps, resolution) = (tl.fps.as_f64(), tl.resolution);
        let (clips, total_secs) = (def.clips(resolution), def.duration);
        let length = ((f64::from(total_secs) * fps).round() as FrameIdx).max(1);
        let base_start = if at_end { (end - length).max(0) } else { 0 };
        for (n, mut clip) in clips.into_iter().enumerate() {
            if n == 0 && !bumper.text.trim().is_empty() {
                clip.title.content = vv_core::Keyframed::constant(bumper.text.clone());
            }
            crate::text_templates::fit_title_to_frame(&mut clip.title, resolution.0);
            let track = edit::add_track(
                &mut session.project,
                &mut session.history,
                timeline_id,
                TrackKind::Video,
            );
            let start = base_start + (f64::from(clip.start_secs) * fps).round() as FrameIdx;
            let len = ((f64::from(clip.length_secs) * fps).round() as FrameIdx).max(1);
            edit::insert_title_len(
                &mut session.project,
                &mut session.history,
                timeline_id,
                clip.title,
                track,
                start,
                len,
            );
        }
        report.insert(label.into(), json!(format!("applied {}", bumper.template)));
    }
    let mut skipped_sections = Vec::new();
    if pack.auto_zoom.is_some() {
        skipped_sections.push("auto_zoom");
    }
    if pack.music.is_some() {
        skipped_sections.push("music");
    }
    if !skipped_sections.is_empty() {
        report.insert("skipped_sections".into(), json!(skipped_sections));
    }
    session
        .history
        .end_group_as(group, CommandLabel::ApplyStylePack);
    Ok(json!({
        "pack_id": pack.id,
        "pack_name": pack.name,
        "report": report,
    }))
}

fn apply_style_pack(session: &mut Session, args: ApplyStylePackArgs) -> ToolResult {
    let timeline_id = vv_mcp::parse_timeline_id(&session.project, &args.timeline_id)?;
    check_revision(session, timeline_id, args.if_revision.as_deref())?;
    Ok(ToolOutput::json(apply_style_pack_inner(
        session,
        timeline_id,
        &args.pack_id,
    )?))
}

fn plan_broll_inner(session: &mut Session, timeline_id: TimelineId, insert: bool) -> Result<Value> {
    let Some(captions) = session.project.captions.get(&timeline_id).cloned() else {
        return Ok(
            json!({ "shots": [], "note": "no captions on timeline yet; run generate_captions first" }),
        );
    };
    let words: Vec<(String, f64, f64)> = captions
        .words
        .iter()
        .map(|w| {
            (
                w.text.clone(),
                w.start_ms as f64 / 1000.0,
                w.end_ms as f64 / 1000.0,
            )
        })
        .collect();
    let on_timeline: Vec<vv_core::MediaId> = session.project.timelines[timeline_id]
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter_map(|c| match c.source {
            vv_core::ClipSource::Media(id) => Some(id),
            _ => None,
        })
        .collect();
    let media: Vec<(vv_core::MediaId, String, f64)> = session
        .project
        .media_pool
        .iter()
        .filter(|(id, item)| {
            item.meta.has_video && item.compound.is_none() && !on_timeline.contains(id)
        })
        .map(|(id, item)| {
            let mut name = item
                .path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(tags) = session.project.media_tags.get(&id) {
                name = format!("{name} {}", tags.join(" "));
            }
            let secs = if item.meta.is_image() {
                3.0
            } else {
                item.meta.duration_frames as f64 / item.meta.fps.as_f64().max(1e-9)
            };
            (id, name, secs)
        })
        .collect();
    let shots = crate::broll::plan(&words, &media);
    let mut inserted = 0usize;
    if insert && !shots.is_empty() {
        let fps = session.project.timelines[timeline_id].fps.as_f64();
        let group = session.history.begin_group();
        let track = crate::timeline_ui::add_track(
            &mut session.project,
            &mut session.history,
            timeline_id,
            TrackKind::Video,
        );
        for &(media_id, start, secs) in &shots {
            let Some(meta) = session
                .project
                .media_pool
                .get(media_id)
                .map(|i| i.meta.clone())
            else {
                continue;
            };
            let drag = if meta.is_image() {
                crate::timeline_ui::MediaDrag::image_secs(media_id, &meta, secs)
            } else {
                crate::timeline_ui::MediaDrag::capped_secs(media_id, &meta, secs)
            };
            edit::insert_media(
                &mut session.project,
                &mut session.history,
                timeline_id,
                MediaInsert {
                    media_id,
                    source_in: drag.source_in,
                    source_out: drag.source_out,
                    video: true,
                    audio: false,
                },
                (start * fps).round() as FrameIdx,
                TargetTracks {
                    video: Some(track),
                    extra_audio: None,
                },
            );
            inserted += 1;
        }
        session
            .history
            .end_group_as(group, CommandLabel::InsertClips);
    }
    let items: Vec<Value> = shots
        .iter()
        .map(|(id, start, secs)| {
            let name = session
                .project
                .media_pool
                .get(*id)
                .and_then(|m| m.path.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            json!({
                "media_id": vv_core::Id::raw(*id).to_string(),
                "name": name,
                "start_secs": start,
                "duration_secs": secs,
            })
        })
        .collect();
    Ok(json!({ "shots": items, "inserted": inserted }))
}

fn plan_broll(session: &mut Session, args: PlanBrollArgs) -> ToolResult {
    let timeline_id = vv_mcp::parse_timeline_id(&session.project, &args.timeline_id)?;
    check_revision(session, timeline_id, args.if_revision.as_deref())?;
    Ok(ToolOutput::json(plan_broll_inner(
        session,
        timeline_id,
        args.insert,
    )?))
}

fn magic_edit(session: &mut Session, args: MagicEditArgs) -> ToolResult {
    let timeline_id = vv_mcp::parse_timeline_id(&session.project, &args.timeline_id)?;
    check_revision(session, timeline_id, args.if_revision.as_deref())?;
    let pack_id = args.pack_id.as_deref().unwrap_or("builtin.dynamic");
    if !all_style_packs().iter().any(|p| p.id == pack_id) {
        return fail(format!("unknown style pack \"{pack_id}\""));
    }
    let voice_preset = args.voice_preset.as_deref().unwrap_or("youtube");
    if vv_core::VoiceEnhancePreset::parse(voice_preset).is_none() {
        return fail(format!(
            "unknown voice preset \"{voice_preset}\" (use podcast, youtube, or clear_speech)"
        ));
    }
    let group = session.history.begin_group();
    let result = (|| -> Result<Value> {
        let style = apply_style_pack_inner(session, timeline_id, pack_id)?;
        let voice = vv_mcp::dispatch(
            session,
            ToolCall::EnhanceVoice(EnhanceVoiceArgs {
                timeline_id: args.timeline_id.clone(),
                track: None,
                preset: Some(voice_preset.to_owned()),
                if_revision: None,
            }),
        );
        let voice_summary = match voice {
            Dispatch::Handled(Ok(out)) => out.value,
            Dispatch::Handled(Err(e)) => json!({ "skipped": e.0 }),
            Dispatch::Deferred(_) => json!("deferred"),
        };
        let broll = if args.insert_broll {
            plan_broll_inner(session, timeline_id, true)?
        } else {
            json!({ "skipped": true })
        };
        let safe_zone = check_safe_zones(
            session,
            CheckSafeZonesArgs {
                timeline_id: args.timeline_id,
                platform: None,
            },
        )?;
        Ok(json!({
            "style_pack": style,
            "voice_enhance": voice_summary,
            "broll": broll,
            "safe_zones": safe_zone.value,
        }))
    })();
    session
        .history
        .end_group_as(group, CommandLabel::ApplyStylePack);
    result.map(ToolOutput::json)
}
