use std::path::{Path, PathBuf};

use super::*;
use vv_media::test_support::{TempDir, ffmpeg};

#[test]
fn cuts_divide_the_range_into_shots() {
    assert_eq!(
        shots(10..100, &[5, 40, 70, 100]),
        vec![10..40, 40..70, 70..100]
    );
    assert_eq!(shots(0..50, &[]), vec![0..50]);
}

#[test]
fn stills_spread_over_more_shots_than_wanted() {
    let shots: Vec<_> = (0..10).map(|i| i * 10..i * 10 + 10).collect();
    assert_eq!(still_frames(&shots, 3), vec![5, 35, 65]);
    assert_eq!(still_frames(&shots[..2], 5), vec![5, 15]);
    assert!(still_frames(&shots, 0).is_empty());
}

#[test]
fn pacing_counts_the_cuts_landing_on_beats() {
    let beats: Vec<f64> = (0..8).map(|i| f64::from(i) * 0.5).collect();
    // Shots of 1.0, 1.0, 0.6 and 1.4 s; the last cut, at 2.6 s, is off the beat.
    let pacing = pacing(0..100, &[25, 50, 65], 25.0, &beats);
    assert_eq!(pacing.shots, 4);
    assert_eq!(pacing.median_secs, 1.0);
    assert_eq!(pacing.min_secs, 0.6);
    assert_eq!(pacing.max_secs, 1.4);
    assert_eq!(pacing.cuts_per_minute, 45.0);
    assert!((pacing.on_beat.unwrap() - 2.0 / 3.0).abs() < 1e-9);
    assert_eq!(pacing.beats_per_shot, Some(2.0));
}

#[test]
fn pacing_without_beats_leaves_the_beat_measures_out() {
    let pacing = pacing(0..50, &[], 25.0, &[]);
    assert_eq!(pacing.shots, 1);
    assert_eq!(pacing.cuts_per_minute, 0.0);
    assert_eq!(pacing.on_beat, None);
    assert_eq!(pacing.beats_per_shot, None);
}

/// Red, blue and green shots of 3 s at 25 fps over a 120 BPM click track,
/// a click on every shot change.
fn three_shots(dir: &Path) -> PathBuf {
    let path = dir.join("edit.mp4");
    let color = |c: &str| format!("color=c={c}:s=64x48:r=25:d=3");
    let (red, blue, green) = (color("red"), color("blue"), color("green"));
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            &red,
            "-f",
            "lavfi",
            "-i",
            &blue,
            "-f",
            "lavfi",
            "-i",
            &green,
            "-f",
            "lavfi",
            "-i",
            "aevalsrc='0.01*(random(0)*2-1)+if(lt(mod(t,0.5),0.05),0.8*exp(-mod(t,0.5)*110)*(random(1)*2-1),0)':s=44100:d=9",
            "-filter_complex",
            "[0:v][1:v][2:v]concat=n=3:v=1:a=0[v]",
            "-map",
            "[v]",
            "-map",
            "3:a",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ],
        &path,
    );
    path
}

#[test]
fn a_reference_reports_its_cuts_tempo_and_one_still_per_shot() {
    let dir = TempDir::new("vv-session-reference");
    let path = three_shots(dir.path());
    let source = Source {
        path: &path,
        fps: 25.0,
        has_video: true,
        audio_stream: Some(0),
    };
    let found = analyze(&source, 0..225, 16, &AtomicBool::new(false)).unwrap();

    assert_eq!(found.cuts, vec![75, 150]);
    let frames: Vec<FrameIdx> = found.stills.iter().map(|s| s.frame).collect();
    assert_eq!(frames, vec![37, 112, 187]);
    let red = &found.stills[0];
    assert_eq!((red.width, red.height), (64, 48));
    assert!(
        red.rgba[0] > 200 && red.rgba[2] < 60,
        "{:?}",
        &red.rgba[..4]
    );
    assert!((36..=37).contains(&found.loudness_db.len()));

    let tempo = found.tempo.as_ref().unwrap();
    assert!((tempo.bpm - 120.0).abs() < 3.0, "bpm {}", tempo.bpm);
    let pacing = pacing(0..225, &found.cuts, 25.0, &tempo.beats);
    assert_eq!(pacing.on_beat, Some(1.0));
    assert_eq!(pacing.beats_per_shot.map(f64::round), Some(6.0));
}

#[test]
fn a_reference_range_starts_where_asked() {
    let dir = TempDir::new("vv-session-reference-range");
    let path = three_shots(dir.path());
    let source = Source {
        path: &path,
        fps: 25.0,
        has_video: true,
        audio_stream: None,
    };
    let found = analyze(&source, 100..225, 16, &AtomicBool::new(false)).unwrap();

    assert_eq!(found.cuts, vec![150]);
    let frames: Vec<FrameIdx> = found.stills.iter().map(|s| s.frame).collect();
    assert_eq!(frames, vec![125, 187]);
    assert_eq!(found.tempo.err(), Some("no_audio"));
    assert!(found.loudness_db.is_empty());
}
