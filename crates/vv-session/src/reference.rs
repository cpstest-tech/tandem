//! What makes a finished edit look the way it does, measured so an agent
//! can imitate it: shot cuts, tempo and how the cuts sit on the beat,
//! loudness over time, and one still per shot.

use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use vv_audio::beat::{self, BeatError, OnsetDetector};
use vv_core::FrameIdx;
use vv_media::{Decoder, RgbReader};
use vv_reframe::{FrameHistogram, find_cuts};

use crate::analysis::{decode_mono, to_db};

/// Longest stretch analysed in one call: every frame is decoded.
pub const MAX_SECS: f64 = 15.0 * 60.0;
/// Frames are compared for cuts within this box.
const CUT_BOX: (u32, u32) = (160, 160);
const STILL_BOX: (u32, u32) = (320, 320);
pub const LOUDNESS_PER_SEC: u32 = 4;
/// A cut this close to a beat counts as on it.
const ON_BEAT_SECS: f64 = 0.07;

pub struct Source<'a> {
    pub path: &'a Path,
    pub fps: f64,
    pub has_video: bool,
    /// `None`: no audio analysis.
    pub audio_stream: Option<usize>,
}

pub struct Still {
    pub frame: FrameIdx,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct Tempo {
    pub bpm: f64,
    /// Seconds of the media.
    pub beats: Vec<f64>,
    pub clarity: f32,
    pub stable: bool,
}

pub struct Reference {
    /// First frame of every shot but the first, media frames.
    pub cuts: Vec<FrameIdx>,
    /// Why there is no tempo: `no_audio`, `too_short`, `silent`, `no_rhythm`.
    pub tempo: Result<Tempo, &'static str>,
    /// RMS in dBFS per 1/`LOUDNESS_PER_SEC` s from the start of the range.
    pub loudness_db: Vec<f32>,
    pub stills: Vec<Still>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pacing {
    pub shots: usize,
    pub cuts_per_minute: f64,
    pub mean_secs: f64,
    pub median_secs: f64,
    pub min_secs: f64,
    pub max_secs: f64,
    /// Share of the cuts within `ON_BEAT_SECS` of a beat.
    pub on_beat: Option<f64>,
    /// Median shot length counted in beats: 1 = a cut every beat.
    pub beats_per_shot: Option<f64>,
}

pub fn analyze(
    source: &Source,
    range: Range<FrameIdx>,
    stills: usize,
    cancel: &AtomicBool,
) -> Result<Reference, String> {
    let fps = source.fps.max(1e-9);
    let (cuts, stills) = if source.has_video {
        let cuts = find_shot_cuts(source.path, range.clone(), fps, cancel)?;
        let frames = still_frames(&shots(range.clone(), &cuts), stills);
        (cuts, decode_stills(source.path, &frames, fps, cancel)?)
    } else {
        (Vec::new(), Vec::new())
    };
    let (tempo, loudness_db) = match source.audio_stream {
        Some(stream) => listen(
            source.path,
            stream,
            (range.start as f64 / fps, range.end as f64 / fps),
            cancel,
        )?,
        None => (Err("no_audio"), Vec::new()),
    };
    Ok(Reference {
        cuts,
        tempo,
        loudness_db,
        stills,
    })
}

/// The shots `cuts` divide `range` into.
pub fn shots(range: Range<FrameIdx>, cuts: &[FrameIdx]) -> Vec<Range<FrameIdx>> {
    let mut bounds = vec![range.start];
    bounds.extend(cuts.iter().copied().filter(|c| range.contains(c)));
    bounds.push(range.end);
    bounds.dedup();
    bounds.windows(2).map(|w| w[0]..w[1]).collect()
}

/// The middle frame of each shot, or of `max` shots spread over all of them.
pub fn still_frames(shots: &[Range<FrameIdx>], max: usize) -> Vec<FrameIdx> {
    if max == 0 || shots.is_empty() {
        return Vec::new();
    }
    let picked = max.min(shots.len());
    (0..picked)
        .map(|i| {
            let shot = &shots[i * shots.len() / picked];
            shot.start + (shot.end - shot.start) / 2
        })
        .collect()
}

/// `beats` in seconds of the media.
pub fn pacing(range: Range<FrameIdx>, cuts: &[FrameIdx], fps: f64, beats: &[f64]) -> Pacing {
    let fps = fps.max(1e-9);
    let mut lengths: Vec<f64> = shots(range.clone(), cuts)
        .iter()
        .map(|s| (s.end - s.start) as f64 / fps)
        .collect();
    lengths.sort_by(f64::total_cmp);
    let median = |sorted: &[f64]| match sorted.len() {
        0 => 0.0,
        n if !n.is_multiple_of(2) => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    };
    let total: f64 = lengths.iter().sum();
    let inner: Vec<FrameIdx> = cuts.iter().copied().filter(|c| range.contains(c)).collect();
    let on_beat = (beats.len() >= 2 && !inner.is_empty()).then(|| {
        let hits = inner
            .iter()
            .filter(|&&c| {
                let at = c as f64 / fps;
                beats.iter().any(|b| (b - at).abs() <= ON_BEAT_SECS)
            })
            .count();
        hits as f64 / inner.len() as f64
    });
    let beats_per_shot = (beats.len() >= 2).then(|| {
        let period = (beats[beats.len() - 1] - beats[0]) / (beats.len() - 1) as f64;
        median(&lengths) / period.max(1e-9)
    });
    Pacing {
        shots: lengths.len(),
        cuts_per_minute: if total > 0.0 {
            inner.len() as f64 * 60.0 / total
        } else {
            0.0
        },
        mean_secs: if lengths.is_empty() {
            0.0
        } else {
            total / lengths.len() as f64
        },
        median_secs: median(&lengths),
        min_secs: lengths.first().copied().unwrap_or(0.0),
        max_secs: lengths.last().copied().unwrap_or(0.0),
        on_beat,
        beats_per_shot,
    }
}

fn media_error(e: vv_media::MediaError) -> String {
    e.to_string()
}

fn find_shot_cuts(
    path: &Path,
    range: Range<FrameIdx>,
    fps: f64,
    cancel: &AtomicBool,
) -> Result<Vec<FrameIdx>, String> {
    let mut decoder = Decoder::open(path).map_err(media_error)?;
    decoder.set_max_size(Some(CUT_BOX));
    if range.start > 0 {
        decoder
            .seek_to_time(range.start as f64 / fps)
            .map_err(media_error)?;
    }
    let mut histograms = Vec::new();
    while let Some((idx, frame)) = decoder.next_frame().map_err(media_error)? {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        if idx >= range.end {
            break;
        }
        if idx >= range.start {
            histograms.push((idx, FrameHistogram::of(&frame)));
        }
    }
    Ok(find_cuts(&histograms, fps))
}

/// `frames` ascending.
fn decode_stills(
    path: &Path,
    frames: &[FrameIdx],
    fps: f64,
    cancel: &AtomicBool,
) -> Result<Vec<Still>, String> {
    let mut decoder = Decoder::open(path).map_err(media_error)?;
    decoder.set_max_size(Some(STILL_BOX));
    let mut stills = Vec::with_capacity(frames.len());
    for &wanted in frames {
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        decoder
            .seek_to_time(wanted as f64 / fps)
            .map_err(media_error)?;
        while let Some((idx, frame)) = decoder.next_frame().map_err(media_error)? {
            if idx < wanted {
                continue;
            }
            let reader = RgbReader::new(&frame);
            let (width, height) = (frame.width, frame.height);
            let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let [r, g, b] = reader.at(x, y);
                    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    rgba.extend([byte(r), byte(g), byte(b), 255]);
                }
            }
            stills.push(Still {
                frame: idx,
                width,
                height,
                rgba,
            });
            break;
        }
    }
    Ok(stills)
}

type Listened = (Result<Tempo, &'static str>, Vec<f32>);

/// Tempo and loudness of one audio stream between seconds `from` and `to`.
fn listen(
    path: &Path,
    stream: usize,
    (from, to): (f64, f64),
    cancel: &AtomicBool,
) -> Result<Listened, String> {
    let window = (beat::SAMPLE_RATE / LOUDNESS_PER_SEC) as usize;
    let mut detector = OnsetDetector::new();
    let mut loudness = Vec::new();
    let (mut sum, mut count) = (0.0f64, 0usize);
    decode_mono(
        path,
        stream,
        beat::SAMPLE_RATE,
        (from, to),
        cancel,
        |mono| {
            detector.push(mono);
            for &s in mono {
                sum += f64::from(s) * f64::from(s);
                count += 1;
                if count == window {
                    loudness.push(to_db((sum / count as f64).sqrt() as f32));
                    (sum, count) = (0.0, 0);
                }
            }
        },
    )?;
    if count > 0 {
        loudness.push(to_db((sum / count as f64).sqrt() as f32));
    }
    let tempo = detector
        .finish()
        .map(|beats| Tempo {
            bpm: beats.bpm,
            beats: beats.times.iter().map(|t| t + from.max(0.0)).collect(),
            clarity: beats.clarity,
            stable: beats.stable,
        })
        .map_err(|e| match e {
            BeatError::TooShort => "too_short",
            BeatError::Silent => "silent",
            BeatError::NoRhythm => "no_rhythm",
        });
    Ok((tempo, loudness))
}

#[cfg(test)]
#[path = "tests/reference.rs"]
mod tests;
