//! Tools that decode or encode media: they run on a worker thread over a
//! snapshot of the project, so the host keeps answering meanwhile.

use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock, RwLock, mpsc};

use serde_json::{Value, json};
use vv_core::{FrameIdx, MediaItem, ProcessingPrecision, Project, Rational, TimelineId};
use vv_session::Session;
use vv_session::analysis::{FLOOR_DB, Level};
use vv_session::export::{ExportError, ExportSettings};
use vv_session::reference::{self, Reference, Still};
use vv_session::transcript::{self, Transcript};

use crate::dispatch::{Dispatch, Pending};
use crate::ids;
use crate::tools::*;

const MAX_WINDOWS: i64 = 20_000;
const DEFAULT_RENDER_WIDTH: u32 = 960;
const DEFAULT_STILLS: usize = 16;
const MAX_STILLS: usize = 36;
const SHEET_GAP: u32 = 4;
const CACHED_TRANSCRIPTS: usize = 32;

static MODELS_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Where the speech model is kept, downloaded there on first use; set by
/// the host from the editor's settings.
pub fn set_models_dir(dir: Option<PathBuf>) {
    *MODELS_DIR.write().unwrap_or_else(|e| e.into_inner()) = dir;
}

fn fail(message: impl Into<String>) -> Dispatch {
    Dispatch::Handled(Err(ToolError(message.into())))
}

/// Runs `work` on its own thread; the result comes back through `Pending`.
fn on_worker(session: &Session, work: impl FnOnce() -> ToolResult + Send + 'static) -> Dispatch {
    let (tx, rx) = mpsc::channel();
    let waker = session.waker();
    std::thread::spawn(move || {
        let _ = tx.send(work());
        waker.wake();
    });
    Dispatch::Deferred(Pending::Worker(rx))
}

/// Runs `render` on the one compositor, set to `precision`: creating a GPU
/// device takes long, so it is not one per render nor per precision.
fn with_compositor<R>(
    precision: ProcessingPrecision,
    render: impl FnOnce(&vv_render::Compositor) -> R,
) -> R {
    static COMPOSITOR: OnceLock<RwLock<vv_render::Compositor>> = OnceLock::new();
    let lock = COMPOSITOR.get_or_init(|| {
        RwLock::new(vv_render::Compositor::new_headless_with_precision(
            precision,
        ))
    });
    loop {
        let compositor = lock.read().unwrap();
        if compositor.precision() == precision {
            return render(&compositor);
        }
        drop(compositor);
        lock.write().unwrap().set_precision(precision);
    }
}

fn export_error(e: ExportError) -> ToolError {
    ToolError(e.to_string())
}

pub fn encode_png(rgba: &[u8], (width, height): (u32, u32)) -> Result<Vec<u8>, ToolError> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(rgba))
        .map_err(|e| ToolError(format!("cannot encode the PNG: {e}")))?;
    Ok(png)
}

pub(crate) fn render_frame(session: &Session, args: RenderFrameArgs) -> Dispatch {
    let project = &session.project;
    let timeline = match ids::timeline_id(project, &args.timeline_id) {
        Ok(id) => id,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let tl = &project.timelines[timeline];
    let length = tl.total_frames();
    if !(0..length).contains(&args.frame) {
        return fail(format!(
            "frame {} is outside the timeline, 0 to {}",
            args.frame,
            length - 1
        ));
    }
    let (full_width, full_height) = tl.resolution;
    let width = args
        .max_width
        .unwrap_or(DEFAULT_RENDER_WIDTH)
        .clamp(1, full_width);
    let height = ((full_height as u64 * width as u64) / full_width as u64).max(1) as u32;
    let snapshot = project.clone();
    let frame = args.frame;
    on_worker(session, move || {
        let rgba = with_compositor(snapshot.precision, |compositor| {
            vv_session::export::render_frame_rgba(
                &snapshot,
                timeline,
                frame,
                (width, height),
                compositor,
            )
        })
        .map_err(export_error)?;
        Ok(ToolOutput {
            value: json!({ "frame": frame, "width": width, "height": height }),
            image_png: Some(encode_png(&rgba, (width, height))?),
        })
    })
}

fn round_db(value: f32) -> f64 {
    (value as f64 * 10.0).round() / 10.0
}

fn levels_output(
    levels: Vec<Level>,
    fps: vv_core::Rational,
    start: i64,
    end: i64,
    window: i64,
) -> ToolOutput {
    ToolOutput::json(json!({
        "fps": crate::json::fps_json(fps),
        "start": start,
        "end": end,
        "window_frames": window,
        "floor_db": FLOOR_DB,
        "rms_db": levels.iter().map(|l| round_db(l.rms_db)).collect::<Vec<_>>(),
        "peak_db": levels.iter().map(|l| round_db(l.peak_db)).collect::<Vec<_>>(),
    }))
}

pub(crate) fn measure_loudness(session: &Session, args: MeasureLoudnessArgs) -> Dispatch {
    let project = &session.project;
    let timeline = match ids::timeline_id(project, &args.timeline_id) {
        Ok(id) => id,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let total = project.timelines[timeline].total_frames();
    let start = args.start.unwrap_or(0);
    let end = args.end.unwrap_or(total).min(total);
    if start < 0 || end <= start {
        return fail(format!("empty range {start}..{end}"));
    }
    if session.export_waits_for_scan(timeline, true) {
        return fail("plugins are being scanned, retry shortly");
    }
    let snapshot = project.clone();
    let revision = session.timeline_revision(timeline);
    on_worker(session, move || {
        let reading = vv_session::analysis::timeline_loudness(&snapshot, timeline, start..end)
            .map_err(|e| ToolError(e.to_string()))?;
        Ok(ToolOutput::json(json!({
            "revision": revision,
            "start": start,
            "end": end,
            "integrated_lufs": reading.integrated_lufs.map(round_db),
            "true_peak_dbtp": reading.true_peak_dbtp.map(round_db),
        })))
    })
}

pub(crate) fn audio_levels(session: &Session, args: AudioLevelsArgs) -> Dispatch {
    let window = args.window.unwrap_or(1);
    if window < 1 {
        return fail("`window` must be at least one frame");
    }
    if args.start < 0 || args.end <= args.start {
        return fail(format!("empty range {}..{}", args.start, args.end));
    }
    let windows = (args.end - args.start + window - 1) / window;
    if windows > MAX_WINDOWS {
        return fail(format!(
            "{windows} windows asked, at most {MAX_WINDOWS}: use a larger `window` or a shorter range"
        ));
    }
    let project = &session.project;
    let (start, end) = (args.start, args.end);
    match (&args.media_id, &args.timeline_id) {
        (Some(media), None) => {
            let media = match ids::media_id(project, media) {
                Ok(id) => id,
                Err(e) => return Dispatch::Handled(Err(e)),
            };
            let item = &project.media_pool[media];
            if item.compound.is_some() {
                return fail("that media is a timeline: pass it as `timeline_id`");
            }
            let stream = match audio_stream(item, args.stream) {
                Ok(stream) => stream,
                Err(e) => return Dispatch::Handled(Err(e)),
            };
            let (path, fps) = (item.path.clone(), item.meta.fps);
            on_worker(session, move || {
                vv_session::analysis::media_audio_levels(&path, stream, fps, start..end, window)
                    .map(|levels| levels_output(levels, fps, start, end, window))
                    .map_err(ToolError)
            })
        }
        (None, Some(timeline)) => {
            let timeline = match ids::timeline_id(project, timeline) {
                Ok(id) => id,
                Err(e) => return Dispatch::Handled(Err(e)),
            };
            if session.export_waits_for_scan(timeline, true) {
                return fail("plugins are being scanned, retry shortly");
            }
            let fps = project.timelines[timeline].fps;
            let snapshot = project.clone();
            on_worker(session, move || {
                vv_session::analysis::timeline_audio_levels(&snapshot, timeline, start..end, window)
                    .map(|levels| levels_output(levels, fps, start, end, window))
                    .map_err(export_error)
            })
        }
        _ => fail("pass either `media_id` or `timeline_id`"),
    }
}

/// The media and its frames `range` (default all of it), for a tool that
/// reads the file.
fn media_range<'a>(
    project: &'a Project,
    media: &str,
    range: Option<[i64; 2]>,
    max_secs: f64,
) -> Result<(&'a MediaItem, Range<FrameIdx>), ToolError> {
    let item = &project.media_pool[ids::media_id(project, media)?];
    if item.compound.is_some() {
        return Err(ToolError(
            "that media is a timeline: export it and import the file".into(),
        ));
    }
    if !item.path.exists() {
        return Err(ToolError(format!(
            "the media is offline: {}",
            item.path.display()
        )));
    }
    let length = item.meta.duration_frames;
    let [start, end] = range.unwrap_or([0, length]);
    if start < 0 || end <= start || end > length {
        return Err(ToolError(format!(
            "range [{start}, {end}) is not inside the media, [0, {length})"
        )));
    }
    let secs = (end - start) as f64 / item.meta.fps.as_f64().max(1e-9);
    if secs > max_secs {
        return Err(ToolError(format!(
            "the range lasts {secs:.0} s, at most {max_secs:.0} s per call: split it"
        )));
    }
    Ok((item, start..end))
}

fn audio_stream(item: &MediaItem, stream: Option<usize>) -> Result<usize, ToolError> {
    let streams = if item.meta.has_audio {
        item.meta.audio_stream_count()
    } else {
        0
    };
    let stream = stream.unwrap_or(0);
    if stream >= streams {
        return Err(ToolError(format!("the media has {streams} audio streams")));
    }
    Ok(stream)
}

type TranscriptKey = (PathBuf, usize, Range<FrameIdx>, Option<String>);

/// Transcripts already made, so an agent can ask again after editing
/// without waiting: the media's frames do not change with the timeline.
fn transcripts() -> &'static Mutex<HashMap<TranscriptKey, Arc<Transcript>>> {
    static CACHE: OnceLock<Mutex<HashMap<TranscriptKey, Arc<Transcript>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

pub(crate) fn transcribe(session: &Session, args: TranscribeArgs) -> Dispatch {
    let (item, range) = match media_range(
        &session.project,
        &args.media_id,
        args.range,
        transcript::MAX_SECS,
    ) {
        Ok(found) => found,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let stream = match audio_stream(item, args.stream) {
        Ok(stream) => stream,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let language = args
        .language
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty());
    if let Some(code) = language
        && !transcript::LANGUAGES.contains(&code)
    {
        return fail(format!(
            "unknown language \"{code}\", one of {}; omit it to detect",
            transcript::LANGUAGES.join(", ")
        ));
    }
    let language = language.map(str::to_owned);
    let Some(models_dir) = MODELS_DIR.read().unwrap_or_else(|e| e.into_inner()).clone() else {
        return fail("no folder for the speech model: choose one in the editor's settings");
    };
    let (path, fps) = (item.path.clone(), item.meta.fps);
    on_worker(session, move || {
        let key = (path.clone(), stream, range.clone(), language.clone());
        let cached = transcripts()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
            .cloned();
        let found = match cached {
            Some(found) => found,
            None => {
                let secs = |frame: FrameIdx| frame as f64 / fps.as_f64().max(1e-9);
                let found = Arc::new(
                    transcript::media_words(
                        &path,
                        stream,
                        (secs(range.start), secs(range.end)),
                        language.as_deref(),
                        &models_dir,
                        &Arc::new(AtomicBool::new(false)),
                    )
                    .map_err(ToolError)?,
                );
                let mut cache = transcripts().lock().unwrap_or_else(|e| e.into_inner());
                if cache.len() >= CACHED_TRANSCRIPTS {
                    cache.clear();
                }
                cache.insert(key, found.clone());
                found
            }
        };
        Ok(ToolOutput::json(transcript_json(&found, fps, range)))
    })
}

pub(crate) fn transcript_json(found: &Transcript, fps: Rational, range: Range<FrameIdx>) -> Value {
    let frame = |ms: u32| {
        ((f64::from(ms) / 1000.0 * fps.as_f64()).round() as FrameIdx).clamp(range.start, range.end)
    };
    let span = |first: &transcript::Word, last: &transcript::Word| {
        let start = frame(first.start_ms);
        (start, frame(last.end_ms).max(start))
    };
    let words: Vec<Value> = found
        .words
        .iter()
        .map(|w| {
            let (start, end) = span(w, w);
            json!({ "text": w.text, "start": start, "end": end })
        })
        .collect();
    let separator = if matches!(found.language.as_str(), "ja" | "zh") {
        ""
    } else {
        " "
    };
    let lines: Vec<Value> = transcript::lines(&found.words)
        .into_iter()
        .map(|line| {
            let words = &found.words[line.clone()];
            let (start, end) = span(&words[0], &words[words.len() - 1]);
            let text: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
            json!({
                "text": text.join(separator),
                "start": start,
                "end": end,
                "words": [line.start, line.end],
            })
        })
        .collect();
    json!({
        "language": found.language,
        "fps": crate::json::fps_json(fps),
        "range": [range.start, range.end],
        "words": words,
        "lines": lines,
    })
}

pub(crate) fn analyze_reference(session: &Session, args: AnalyzeReferenceArgs) -> Dispatch {
    let (item, range) = match media_range(
        &session.project,
        &args.media_id,
        args.range,
        reference::MAX_SECS,
    ) {
        Ok(found) => found,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    if item.meta.is_image() {
        return fail("that media is a still image, not an edit");
    }
    let stills = args.stills.unwrap_or(DEFAULT_STILLS);
    if stills > MAX_STILLS {
        return fail(format!("at most {MAX_STILLS} stills"));
    }
    let stream = if item.meta.has_audio || args.stream.is_some() {
        match audio_stream(item, args.stream) {
            Ok(stream) => Some(stream),
            Err(e) => return Dispatch::Handled(Err(e)),
        }
    } else {
        None
    };
    let (path, fps, has_video) = (item.path.clone(), item.meta.fps, item.meta.has_video);
    on_worker(session, move || {
        let source = reference::Source {
            path: &path,
            fps: fps.as_f64(),
            has_video,
            audio_stream: stream,
        };
        let found = reference::analyze(&source, range.clone(), stills, &AtomicBool::new(false))
            .map_err(ToolError)?;
        let columns = sheet_columns(found.stills.len());
        let mut output = ToolOutput::json(reference_json(&found, fps, range, columns));
        if !found.stills.is_empty() {
            let (rgba, size) = contact_sheet(&found.stills, columns);
            output.image_png = Some(encode_png(&rgba, size)?);
        }
        Ok(output)
    })
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

pub(crate) fn reference_json(
    found: &Reference,
    fps: Rational,
    range: Range<FrameIdx>,
    columns: usize,
) -> Value {
    let rate = fps.as_f64().max(1e-9);
    let beats = found.tempo.as_ref().map_or(&[][..], |t| t.beats.as_slice());
    let pacing = reference::pacing(range.clone(), &found.cuts, rate, beats);
    let shots: Vec<Value> = reference::shots(range.clone(), &found.cuts)
        .iter()
        .map(|s| json!({ "start": s.start, "end": s.end, "secs": round2((s.end - s.start) as f64 / rate) }))
        .collect();
    let tempo = match &found.tempo {
        Ok(t) => json!({
            "bpm": (t.bpm * 10.0).round() / 10.0,
            "clarity": round2(f64::from(t.clarity)),
            "stable": t.stable,
            "beats": t.beats.iter().map(|b| (b * rate).round() as FrameIdx).collect::<Vec<_>>(),
        }),
        Err(reason) => json!({ "unavailable": reason }),
    };
    json!({
        "fps": crate::json::fps_json(fps),
        "range": [range.start, range.end],
        "duration_secs": round2((range.end - range.start) as f64 / rate),
        "pacing": {
            "shots": pacing.shots,
            "cuts_per_minute": round2(pacing.cuts_per_minute),
            "mean_shot_secs": round2(pacing.mean_secs),
            "median_shot_secs": round2(pacing.median_secs),
            "shortest_shot_secs": round2(pacing.min_secs),
            "longest_shot_secs": round2(pacing.max_secs),
            "cuts_on_beat": pacing.on_beat.map(round2),
            "beats_per_shot": pacing.beats_per_shot.map(round2),
        },
        "shots": shots,
        "tempo": tempo,
        "loudness": {
            "windows_per_sec": reference::LOUDNESS_PER_SEC,
            "rms_db": found.loudness_db.iter().map(|&d| round_db(d)).collect::<Vec<_>>(),
        },
        "contact_sheet": {
            "columns": columns,
            "frames": found.stills.iter().map(|s| s.frame).collect::<Vec<_>>(),
        },
    })
}

pub(crate) fn sheet_columns(stills: usize) -> usize {
    ((stills as f64).sqrt().ceil() as usize).clamp(1, 6)
}

/// The stills in rows of `columns`, left to right, on black.
pub(crate) fn contact_sheet(stills: &[Still], columns: usize) -> (Vec<u8>, (u32, u32)) {
    let tile_w = stills.iter().map(|s| s.width).max().unwrap_or(1);
    let tile_h = stills.iter().map(|s| s.height).max().unwrap_or(1);
    let columns = columns.clamp(1, stills.len().max(1));
    let rows = stills.len().div_ceil(columns).max(1);
    let width = columns as u32 * (tile_w + SHEET_GAP) - SHEET_GAP;
    let height = rows as u32 * (tile_h + SHEET_GAP) - SHEET_GAP;
    let mut rgba = [0, 0, 0, 255].repeat(width as usize * height as usize);
    for (i, still) in stills.iter().enumerate() {
        let x0 = (i % columns) as u32 * (tile_w + SHEET_GAP);
        let y0 = (i / columns) as u32 * (tile_h + SHEET_GAP);
        let row = still.width as usize * 4;
        for y in 0..still.height {
            let from = y as usize * row;
            let to = ((y0 + y) as usize * width as usize + x0 as usize) * 4;
            rgba[to..to + row].copy_from_slice(&still.rgba[from..from + row]);
        }
    }
    (rgba, (width, height))
}

fn export_range(
    project: &Project,
    timeline: TimelineId,
    range: Option<[i64; 2]>,
) -> Result<std::ops::Range<FrameIdx>, ToolError> {
    let length = project.timelines[timeline].total_frames();
    let [start, end] = range.unwrap_or([0, length]);
    if start < 0 || end <= start || end > length {
        return Err(ToolError(format!(
            "range [{start}, {end}) is not inside the timeline, [0, {length})"
        )));
    }
    Ok(start..end)
}

pub(crate) fn export(session: &mut Session, args: ExportArgs) -> ToolResult {
    let timeline = ids::timeline_id(&session.project, &args.timeline_id)?;
    let range = export_range(&session.project, timeline, args.range)?;
    let path = PathBuf::from(&args.path);
    if path.file_name().is_none() || path.is_dir() {
        return Err(ToolError(format!("{} is not a file path", args.path)));
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty())
        && !parent.is_dir()
    {
        return Err(ToolError(format!(
            "folder {} does not exist",
            parent.display()
        )));
    }
    let scale = args.scale_percent.unwrap_or(100);
    if !(1..=100).contains(&scale) {
        return Err(ToolError("scale_percent goes from 1 to 100".into()));
    }
    let mut settings = ExportSettings::preferred(path);
    settings.scale_percent = scale;
    if let (Some(w), Some(h)) = (args.width, args.height) {
        if w < 2 || h < 2 || w % 2 != 0 || h % 2 != 0 {
            return Err(ToolError(
                "custom width and height must be even and >= 2".into(),
            ));
        }
        settings.custom_size = Some((w, h));
    } else if args.width.is_some() || args.height.is_some() {
        return Err(ToolError("pass both `width` and `height` together".into()));
    }
    if let Some(aspect) = args.aspect {
        settings.aspect = match aspect {
            ExportAspectArg::Fit => vv_session::export::AspectMode::Fit,
            ExportAspectArg::Fill => vv_session::export::AspectMode::Fill,
            ExportAspectArg::Stretch => vv_session::export::AspectMode::Stretch,
        };
    }
    if let Some([num, den]) = args.fps {
        if num <= 0 || den <= 0 {
            return Err(ToolError(format!("invalid fps {num}/{den}")));
        }
        settings.fps = Some(Rational::new(num, den));
    }
    if let Some(codec) = args.codec {
        let vc = match codec {
            ExportCodecArg::X264 => vv_media::VideoCodec::X264,
            ExportCodecArg::Nvenc => vv_media::VideoCodec::Nvenc,
            ExportCodecArg::VideoToolbox => vv_media::VideoCodec::VideoToolbox,
            ExportCodecArg::Vulkan => vv_media::VideoCodec::Vulkan,
        };
        settings.video = vv_media::VideoSettings::for_codec(vc);
    }
    if args.audio_only {
        let format = match args.audio_format.unwrap_or(AudioFileFormatArg::Wav) {
            AudioFileFormatArg::Mp3 => vv_media::AudioFileFormat::Mp3,
            AudioFileFormatArg::Wav => vv_media::AudioFileFormat::Wav,
            AudioFileFormatArg::Flac => vv_media::AudioFileFormat::Flac,
            AudioFileFormatArg::Aac => vv_media::AudioFileFormat::Aac,
        };
        settings.video_enabled = false;
        settings.audio_file = Some(vv_session::export::AudioFileExport {
            format,
            bitrate_kbps: args.audio_bitrate_kbps.unwrap_or(192),
        });
    } else if let Some(fmt) = args.audio_format {
        let format = match fmt {
            AudioFileFormatArg::Mp3 => vv_media::AudioFileFormat::Mp3,
            AudioFileFormatArg::Wav => vv_media::AudioFileFormat::Wav,
            AudioFileFormatArg::Flac => vv_media::AudioFileFormat::Flac,
            AudioFileFormatArg::Aac => vv_media::AudioFileFormat::Aac,
        };
        settings.audio_file = Some(vv_session::export::AudioFileExport {
            format,
            bitrate_kbps: args.audio_bitrate_kbps.unwrap_or(192),
        });
    }
    if !args.audio && !args.audio_only {
        settings.audio = None;
    }
    if session.export_waits_for_scan(timeline, settings.audio.is_some()) {
        return Err(ToolError("plugins are being scanned, retry shortly".into()));
    }
    let total = range.end - range.start;
    let (job, _) = session
        .export(timeline, settings, range)
        .ok_or_else(|| ToolError("another export is running".into()))?;
    Ok(ToolOutput::json(json!({
        "job_id": job.to_string(),
        "total_frames": total,
    })))
}

fn job_id(args: &JobArgs) -> Result<vv_session::JobId, ToolError> {
    args.job_id
        .trim()
        .parse()
        .map_err(|_| ToolError(format!("malformed job id \"{}\"", args.job_id)))
}

pub(crate) fn export_status(session: &Session, args: JobArgs) -> ToolResult {
    let job = job_id(&args)?;
    let progress = session
        .export_progress(job)
        .ok_or_else(|| ToolError(format!("no export \"{}\"", args.job_id)))?;
    let p = progress.lock().unwrap();
    let state = match (&p.error, p.done) {
        (Some(ExportError::Cancelled), _) => "cancelled",
        (Some(_), _) => "failed",
        (None, true) => "done",
        (None, false) => "running",
    };
    let elapsed = p.live_elapsed().as_secs_f64();
    Ok(ToolOutput::json(json!({
        "state": state,
        "current_frame": p.current_frame,
        "frames_written": p.current_frame,
        "total_frames": p.total_frames,
        "elapsed_secs": elapsed,
        "elapsed_seconds": elapsed,
        "fps": p.fps(),
        "stage_fps": {
            "decode": p.decode.fps(),
            "compose": p.compose.fps(),
            "encode": p.encode.fps(),
        },
        "error": p.error.as_ref().map(ToString::to_string),
    })))
}

pub(crate) fn render_media_frame(session: &Session, args: RenderMediaFrameArgs) -> Dispatch {
    let item = match ids::media_id(&session.project, &args.media_id) {
        Ok(id) => &session.project.media_pool[id],
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    if item.compound.is_some() {
        return fail("that media is a timeline: use `render_frame`");
    }
    if !item.meta.has_video {
        return fail("that media has no video stream");
    }
    if !item.path.exists() {
        return fail(format!("media is offline: {}", item.path.display()));
    }
    let path = item.path.clone();
    let is_image = item.meta.is_image();
    let fps = item.meta.fps;
    let duration = item.meta.duration_frames;
    let frame = args.frame;
    if frame < 0 || (!is_image && frame >= duration) {
        return fail(format!("frame {frame} is outside [0, {duration})"));
    }
    let max_width = args.max_width.unwrap_or(DEFAULT_RENDER_WIDTH).max(1);
    on_worker(session, move || {
        let mut decoder = if is_image {
            vv_media::Decoder::open_image(&path)
        } else {
            vv_media::Decoder::open(&path)
        }
        .map_err(|e| ToolError(format!("cannot open media: {e}")))?;
        if !is_image && frame > 0 {
            let secs = frame as f64 / fps.as_f64().max(1e-9);
            decoder
                .seek_to_time(secs)
                .map_err(|e| ToolError(format!("seek failed: {e}")))?;
        }
        let decoded = loop {
            match decoder
                .next_frame()
                .map_err(|e| ToolError(format!("decode failed: {e}")))?
            {
                Some((idx, f)) if is_image || idx >= frame => break f,
                Some(_) => continue,
                None => return Err(ToolError("no frame decoded at that position".into())),
            }
        };
        let thumb = vv_media::thumbnail::downscale_to_rgba(&decoded, max_width);
        Ok(ToolOutput {
            value: json!({
                "frame": frame,
                "width": thumb.width,
                "height": thumb.height,
                "source_width": decoded.width,
                "source_height": decoded.height,
            }),
            image_png: Some(encode_png(&thumb.rgba, (thumb.width, thumb.height))?),
        })
    })
}

pub(crate) fn detect_silences(session: &Session, args: DetectSilencesArgs) -> Dispatch {
    let item = match ids::media_id(&session.project, &args.media_id) {
        Ok(id) => &session.project.media_pool[id],
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    if item.compound.is_some() {
        return fail("that media is a timeline: pass a media file");
    }
    if !item.path.exists() {
        return fail(format!("media is offline: {}", item.path.display()));
    }
    let stream = match audio_stream(item, args.stream) {
        Ok(s) => s,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let path = item.path.clone();
    let fps = item.meta.fps;
    let threshold = args.threshold.unwrap_or(0.5).clamp(0.0, 1.0);
    let min_silence_secs = f64::from(args.min_silence_ms.unwrap_or(300)) / 1000.0;
    on_worker(session, move || {
        let analysis = vv_session::silence::media_speech(&path, stream, |_| {
            std::ops::ControlFlow::Continue(())
        })
        .map_err(ToolError)?;
        let spans = vv_session::silence::non_speech_spans(&analysis, threshold);
        let rate = fps.as_f64().max(1e-9);
        let silences: Vec<Value> = spans
            .into_iter()
            .filter(|&(s, e)| (e - s) >= min_silence_secs)
            .map(|(s, e)| {
                let start_frame = (s * rate).round() as i64;
                let end_frame = (e * rate).round() as i64;
                json!({
                    "start_secs": s,
                    "end_secs": e,
                    "duration_secs": e - s,
                    "start_frame": start_frame,
                    "end_frame": end_frame,
                })
            })
            .collect();
        Ok(ToolOutput::json(json!({
            "media_id": args.media_id,
            "fps": crate::json::fps_json(fps),
            "threshold": threshold,
            "min_silence_ms": args.min_silence_ms.unwrap_or(300),
            "silences": silences,
            "count": silences.len(),
        })))
    })
}

pub(crate) fn generate_captions(session: &mut Session, args: GenerateCaptionsArgs) -> Dispatch {
    let timeline = match ids::timeline_id(&session.project, &args.timeline_id) {
        Ok(id) => id,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    if let Err(e) = ids::check_revision(session, timeline, args.if_revision.as_deref()) {
        return Dispatch::Handled(Err(e));
    }
    let template_id = args
        .template_id
        .as_deref()
        .unwrap_or(vv_core::captions::DEFAULT_TEMPLATE);
    let template = match crate::edit_tools::resolve_subtitle_template(template_id) {
        Ok(t) => t,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let target_track = match crate::edit_tools::resolve_subtitle_track(
        &session.project,
        timeline,
        args.track.as_deref(),
    ) {
        Ok(t) => t,
        Err(e) => return Dispatch::Handled(Err(e)),
    };
    let stored = session.project.captions.get(&timeline);
    if let Some(words) = args.words {
        let words: Vec<vv_core::CaptionWord> = words
            .into_iter()
            .map(|w| vv_core::CaptionWord {
                text: w.text,
                start_ms: w.start_ms,
                end_ms: w.end_ms.max(w.start_ms),
            })
            .collect();
        if words.is_empty() {
            return fail("caption words must not be empty");
        }
        let language = args
            .language
            .or_else(|| stored.map(|c| c.language.clone()))
            .unwrap_or_default();
        return Dispatch::Handled(crate::edit_tools::commit_captions(
            session,
            timeline,
            target_track,
            template,
            language,
            words,
            args.linked,
        ));
    }
    if !args.force_transcribe
        && args.media_id.is_none()
        && let Some(existing) = stored
        && !existing.words.is_empty()
    {
        let language = args.language.unwrap_or_else(|| existing.language.clone());
        let words = existing.words.clone();
        return Dispatch::Handled(crate::edit_tools::commit_captions(
            session,
            timeline,
            target_track,
            template,
            language,
            words,
            args.linked,
        ));
    }
    let language = args
        .language
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty());
    if let Some(code) = language
        && !transcript::LANGUAGES.contains(&code)
    {
        return fail(format!(
            "unknown language \"{code}\", one of {}; omit it to detect",
            transcript::LANGUAGES.join(", ")
        ));
    }
    let language = language.map(str::to_owned);
    let Some(models_dir) = MODELS_DIR.read().unwrap_or_else(|e| e.into_inner()).clone() else {
        return fail("no folder for the speech model: choose one in the editor's settings");
    };
    let (tx, rx) = mpsc::channel();
    let waker = session.waker();
    if let Some(media_id) = &args.media_id {
        let (item, range) =
            match media_range(&session.project, media_id, args.range, transcript::MAX_SECS) {
                Ok(found) => found,
                Err(e) => return Dispatch::Handled(Err(e)),
            };
        let stream = match audio_stream(item, args.stream) {
            Ok(stream) => stream,
            Err(e) => return Dispatch::Handled(Err(e)),
        };
        let (path, fps) = (item.path.clone(), item.meta.fps);
        std::thread::spawn(move || {
            let secs = |frame: FrameIdx| frame as f64 / fps.as_f64().max(1e-9);
            let res = transcript::media_words(
                &path,
                stream,
                (secs(range.start), secs(range.end)),
                language.as_deref(),
                &models_dir,
                &Arc::new(AtomicBool::new(false)),
            )
            .map_err(ToolError);
            let _ = tx.send(res);
            waker.wake();
        });
    } else {
        if session.project.timelines[timeline].total_frames() <= 0 {
            return fail("timeline is empty");
        }
        let snapshot = session.project.clone();
        std::thread::spawn(move || {
            let res = transcript::timeline_words(
                &snapshot,
                timeline,
                language.as_deref(),
                &models_dir,
                &Arc::new(AtomicBool::new(false)),
            )
            .map_err(ToolError);
            let _ = tx.send(res);
            waker.wake();
        });
    }
    Dispatch::Deferred(Pending::Captions {
        timeline,
        target_track,
        template,
        linked: args.linked,
        rx,
    })
}

pub(crate) fn cancel_export(session: &Session, args: JobArgs) -> ToolResult {
    let job = job_id(&args)?;
    if !session.cancel_export(job) {
        return Err(ToolError(format!(
            "export \"{}\" is not running",
            args.job_id
        )));
    }
    Ok(ToolOutput::json(json!({ "cancelling": args.job_id })))
}

#[cfg(test)]
#[path = "tests/media_tools.rs"]
mod tests;
