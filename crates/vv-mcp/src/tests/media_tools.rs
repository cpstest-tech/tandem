use super::*;
use crate::dispatch::tests::{clip_file, create, error, import, ok, run_deferred, test_dir};
use crate::{ToolCall, dispatch};
use serde_json::Value;
use std::path::Path;
use vv_session::transcript::Word;

/// 2 s at 25 fps, 64x48, whose luma is 5 x the frame number.
fn numbered_frames(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("numbered.mp4");
    vv_media::test_support::ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x48:r=25:d=2,format=yuv420p,geq=lum='N*5':cb=128:cr=128",
            "-c:v",
            "libx264",
            "-qp",
            "0",
            "-pix_fmt",
            "yuv420p",
        ],
        &path,
    );
    path
}

/// 1 s of silence, then 1 s of tone.
fn silence_then_tone(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("speech.wav");
    vv_media::test_support::ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=mono:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1",
            "-filter_complex",
            "[0][1]concat=n=2:v=0:a=1",
        ],
        &path,
    );
    path
}

fn media_id(value: &Value) -> String {
    value["media"][0]["id"].as_str().unwrap().to_owned()
}

fn timeline_from(session: &mut Session, media: &str) -> String {
    let mut args = create("T");
    args.from_media = Some(media.into());
    ok(session, ToolCall::CreateTimeline(args))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn insert(session: &mut Session, timeline: &str, media: &str, source_in: i64) {
    ok(
        session,
        ToolCall::InsertClip(InsertClipArgs {
            timeline_id: timeline.into(),
            if_revision: None,
            media_id: media.into(),
            at: 0,
            source_in: Some(source_in),
            source_out: None,
            video_track: None,
            audio_track: None,
            video: true,
            audio: true,
        }),
    );
}

fn decode_png(png: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    (info.width, info.height, pixels)
}

#[test]
fn render_frame_shows_exactly_the_asked_frame() {
    let dir = test_dir("render-frame");
    let path = numbered_frames(&dir);
    let mut session = Session::default();
    let media = media_id(&import(&mut session, &[&path]));
    let timeline = timeline_from(&mut session, &media);
    insert(&mut session, &timeline, &media, 3);

    let render = |frame| {
        ToolCall::RenderFrame(RenderFrameArgs {
            timeline_id: timeline.clone(),
            frame,
            max_width: Some(32),
        })
    };
    let output = run_deferred(&mut session, render(10)).unwrap();

    assert_eq!(output.value["width"], 32);
    assert_eq!(output.value["height"], 24);
    let (width, height, pixels) = decode_png(&output.image_png.unwrap());
    assert_eq!((width, height), (32, 24));
    // Timeline frame 10 = source frame 13: luma 65, limited range → ~57 RGB.
    let center = ((12 * 32 + 16) * 4) as usize;
    let red = pixels[center] as i32;
    assert!((red - 57).abs() <= 3, "red={red}");

    let length = session
        .project
        .timelines
        .values()
        .next()
        .unwrap()
        .total_frames();
    assert!(error(&mut session, render(length)).starts_with(&format!("frame {length} is outside")));
}

#[test]
fn audio_levels_of_a_media_and_of_the_timeline() {
    let dir = test_dir("audio-levels");
    let path = silence_then_tone(&dir);
    let mut session = Session::default();
    let media = media_id(&import(&mut session, &[&path]));
    let fps = session.project.media_pool.values().next().unwrap().meta.fps;
    let second = fps.as_f64().round() as i64;

    let levels = |media_id: Option<String>, timeline_id: Option<String>, window| {
        ToolCall::GetAudioLevels(AudioLevelsArgs {
            media_id,
            stream: None,
            timeline_id,
            start: 0,
            end: 2 * second,
            window,
        })
    };
    let result = run_deferred(
        &mut session,
        levels(Some(media.clone()), None, Some(second)),
    )
    .unwrap()
    .value;
    let rms: Vec<f64> = result["rms_db"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert_eq!(rms.len(), 2);
    assert_eq!(rms[0], -120.0);
    assert!(rms[1] > -30.0, "{rms:?}");

    let timeline = timeline_from(&mut session, &media);
    insert(&mut session, &timeline, &media, 0);
    let mixed = run_deferred(
        &mut session,
        levels(None, Some(timeline.clone()), Some(second)),
    )
    .unwrap()
    .value;
    assert_eq!(mixed["rms_db"][0], -120.0);
    assert!(mixed["rms_db"][1].as_f64().unwrap() > -30.0);

    assert_eq!(
        error(
            &mut session,
            levels(Some(media.clone()), Some(timeline), None)
        ),
        "pass either `media_id` or `timeline_id`"
    );
    let mut too_many = AudioLevelsArgs {
        media_id: Some(media),
        stream: None,
        timeline_id: None,
        start: 0,
        end: 30_000,
        window: Some(1),
    };
    assert!(
        error(&mut session, ToolCall::GetAudioLevels(too_many.clone())).contains("at most 20000")
    );
    too_many.stream = Some(1);
    too_many.end = 10;
    assert_eq!(
        error(&mut session, ToolCall::GetAudioLevels(too_many)),
        "the media has 1 audio streams"
    );
}

#[test]
fn timeline_audio_levels_wait_for_the_plugin_scan() {
    let dir = test_dir("levels-scan");
    let path = silence_then_tone(&dir);
    let mut session = Session::default();
    let media = media_id(&import(&mut session, &[&path]));
    let timeline = timeline_from(&mut session, &media);
    insert(&mut session, &timeline, &media, 0);
    let id = ids::timeline_id(&session.project, &timeline).unwrap();
    let mut effect = vv_core::AudioEffect::new(vv_core::AudioEffectKind::Vst3(
        vv_plugin::testing::fixture_effect_of("0123456789ABCDEF0123456789ABCDEF", &[]),
    ));
    effect.enabled = true;
    session.project.timelines[id].master.effects.push(effect);
    let fps = session.project.timelines[id].fps.as_f64().round() as i64;
    let levels = || {
        ToolCall::GetAudioLevels(AudioLevelsArgs {
            media_id: None,
            stream: None,
            timeline_id: Some(timeline.clone()),
            start: 0,
            end: 2 * fps,
            window: Some(fps),
        })
    };

    vv_plugin::set_scanning(true);
    let Dispatch::Handled(refused) = dispatch(&mut session, levels()) else {
        panic!("levels must be refused before rendering");
    };
    assert_eq!(
        refused.unwrap_err().0,
        "plugins are being scanned, retry shortly"
    );
    vv_plugin::set_scanning(false);
    let result = run_deferred(&mut session, levels()).unwrap().value;
    assert_eq!(result["rms_db"].as_array().unwrap().len(), 2);
}

#[test]
fn export_runs_in_the_background_and_reports_its_state() {
    let dir = test_dir("export");
    let mut session = Session::default();
    let timeline = ok(&mut session, ToolCall::CreateTimeline(create("T")))["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        &mut session,
        ToolCall::AddSolidColor(AddSolidColorArgs {
            timeline_id: timeline.clone(),
            if_revision: None,
            at: 0,
            duration: Some(10),
            track: None,
            color: None,
        }),
    );
    let export = |path: std::path::PathBuf| {
        ToolCall::Export(ExportArgs {
            timeline_id: timeline.clone(),
            path: path.display().to_string(),
            range: None,
            scale_percent: Some(10),
            audio: false,
            width: None,
            height: None,
            aspect: None,
            fps: None,
            codec: None,
            audio_only: false,
            audio_format: None,
            audio_bitrate_kbps: None,
        })
    };
    assert!(error(&mut session, export(dir.join("nope/out.mp4"))).starts_with("folder "));

    let output = dir.join("out.mp4");
    let started = ok(&mut session, export(output.clone()));
    assert_eq!(started["total_frames"], 10);
    let job = JobArgs {
        job_id: started["job_id"].as_str().unwrap().into(),
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let status = loop {
        session.tick();
        let status = ok(&mut session, ToolCall::ExportStatus(job.clone()));
        if status["state"] != "running" {
            break status;
        }
        assert!(std::time::Instant::now() < deadline, "export never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    assert_eq!(status["state"], "done", "{status}");
    assert_eq!(status["current_frame"], 10);
    assert!(output.exists());
    assert!(error(&mut session, ToolCall::CancelExport(job)).ends_with("is not running"));
    assert_eq!(
        error(
            &mut session,
            ToolCall::ExportStatus(JobArgs {
                job_id: "999".into()
            })
        ),
        "no export \"999\""
    );
    assert!(matches!(
        dispatch(&mut session, ToolCall::GetProject),
        crate::Dispatch::Handled(Ok(_))
    ));
}

fn transcribe_args(media: &str) -> TranscribeArgs {
    TranscribeArgs {
        media_id: media.into(),
        stream: None,
        range: None,
        language: None,
    }
}

#[test]
fn transcribe_refuses_what_it_cannot_hear() {
    let dir = test_dir("transcribe-refusals");
    let (video, audio) = (numbered_frames(&dir), silence_then_tone(&dir));
    let mut session = Session::default();
    let video = media_id(&import(&mut session, &[&video]));
    let audio = media_id(&import(&mut session, &[&audio]));
    let mut transcribe = |args| error(&mut session, ToolCall::Transcribe(args));

    assert_eq!(
        transcribe(transcribe_args(&video)),
        "the media has 0 audio streams"
    );
    let mut args = transcribe_args(&audio);
    args.language = Some("xx".into());
    assert!(transcribe(args).starts_with("unknown language \"xx\""));
    let mut args = transcribe_args(&audio);
    args.range = Some([0, 10_000]);
    assert!(transcribe(args).contains("is not inside the media"));
    assert!(transcribe(transcribe_args(&audio)).starts_with("no folder for the speech model"));
}

#[test]
fn a_transcript_is_given_in_media_frames_with_its_lines() {
    let word = |text: &str, start_ms, end_ms| Word {
        text: text.into(),
        start_ms,
        end_ms,
    };
    let found = Transcript {
        language: "it".into(),
        words: vec![
            word("Ciao", 1000, 1400),
            word("a", 1440, 1500),
            word("tutti.", 1500, 2000),
            word("Oggi", 4000, 4400),
        ],
    };
    let value = transcript_json(&found, Rational::new(25, 1), 0..100);

    assert_eq!(value["language"], "it");
    assert_eq!(
        value["words"][0],
        serde_json::json!({ "text": "Ciao", "start": 25, "end": 35 })
    );
    // Clamped to the end of the range.
    assert_eq!(value["words"][3]["end"], 100);
    assert_eq!(
        value["lines"],
        serde_json::json!([
            { "text": "Ciao a tutti.", "start": 25, "end": 50, "words": [0, 3] },
            { "text": "Oggi", "start": 100, "end": 100, "words": [3, 4] },
        ])
    );
}

#[test]
fn analyze_reference_returns_pacing_and_a_contact_sheet() {
    let dir = test_dir("analyze-reference");
    let path = clip_file(&dir, "edit.mp4");
    let mut session = Session::default();
    let media = media_id(&import(&mut session, &[&path]));
    let args = |stills| AnalyzeReferenceArgs {
        media_id: media.clone(),
        stream: None,
        range: None,
        stills: Some(stills),
    };

    assert_eq!(
        error(&mut session, ToolCall::AnalyzeReference(args(37))),
        "at most 36 stills"
    );
    let output = run_deferred(&mut session, ToolCall::AnalyzeReference(args(4))).unwrap();
    let value = &output.value;
    let shots = value["shots"].as_array().unwrap().len();
    assert_eq!(value["pacing"]["shots"], shots);
    assert_eq!(value["tempo"]["unavailable"], "too_short");
    assert!(!value["loudness"]["rms_db"].as_array().unwrap().is_empty());
    let stills = value["contact_sheet"]["frames"].as_array().unwrap().len();
    assert_eq!(stills, shots.min(4));
    let (width, _, _) = decode_png(&output.image_png.unwrap());
    let columns = sheet_columns(stills) as u32;
    assert_eq!(width, columns * 64 + (columns - 1) * SHEET_GAP);
}

#[test]
fn a_contact_sheet_puts_the_stills_in_rows() {
    let still = |frame, value: u8| Still {
        frame,
        width: 2,
        height: 1,
        rgba: [value, value, value, 255].repeat(2),
    };
    let (rgba, size) = contact_sheet(&[still(0, 10), still(1, 20), still(2, 30)], 2);

    assert_eq!(size, (8, 6));
    let at = |x: usize, y: usize| rgba[(y * 8 + x) * 4];
    assert_eq!(at(0, 0), 10);
    assert_eq!(at(7, 0), 20);
    assert_eq!(at(1, 5), 30);
    assert_eq!(at(3, 0), 0);
    assert_eq!(at(6, 5), 0);
    assert_eq!(sheet_columns(0), 1);
    assert_eq!(sheet_columns(16), 4);
    assert_eq!(sheet_columns(36), 6);
}

#[test]
fn export_progress_live_elapsed_ticks_before_first_frame() {
    let mut progress = vv_session::export::ExportProgress {
        started_at: Some(std::time::Instant::now() - std::time::Duration::from_millis(250)),
        total_frames: 100,
        ..Default::default()
    };
    assert!(progress.live_elapsed().as_millis() >= 200);
    assert!(progress.fps().is_none());
    progress.current_frame = 10;
    assert!(progress.fps().unwrap() > 0.0);
    progress.done = true;
    progress.elapsed = std::time::Duration::from_secs(2);
    assert_eq!(progress.live_elapsed(), std::time::Duration::from_secs(2));
}
