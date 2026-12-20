//! The words spoken (or sung) in a stretch of a media, for an agent that
//! cuts by text or times lyrics.

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub use vv_transcribe::{LANGUAGES, Transcript, Word};

use crate::analysis::decode_mono;

/// A pause this long starts a new line.
const LINE_PAUSE_MS: u32 = 600;
const MAX_LINE_WORDS: usize = 12;

/// The whole stretch is held as 16 kHz samples: about 4 MB a minute.
pub const MAX_SECS: f64 = 30.0 * 60.0;

/// Words of one audio stream of the media at `path` between seconds
/// `from` and `to`, their times in milliseconds of the media. The model is
/// downloaded into `models_dir` on first use.
pub fn media_words(
    path: &Path,
    stream: usize,
    (from, to): (f64, f64),
    language: Option<&str>,
    models_dir: &Path,
    cancel: &Arc<AtomicBool>,
) -> Result<Transcript, String> {
    let progress = Arc::new(vv_transcribe::Progress::default());
    let model = vv_transcribe::Model::preferred();
    let model_path = vv_transcribe::ensure_model(models_dir, model, &progress, cancel)
        .map_err(|e| format!("speech model: {e}"))?;
    let mut samples = Vec::new();
    decode_mono(
        path,
        stream,
        vv_transcribe::SAMPLE_RATE,
        (from, to),
        cancel,
        |chunk| samples.extend_from_slice(chunk),
    )?;
    if samples.is_empty() {
        return Err("no audio in that range".into());
    }
    let mut transcript =
        vv_transcribe::transcribe(model, &model_path, &samples, language, &progress, cancel)
            .map_err(|e| e.to_string())?;
    shift(
        &mut transcript.words,
        (from.max(0.0) * 1000.0).round() as u32,
    );
    Ok(transcript)
}

pub(crate) fn shift(words: &mut [Word], offset_ms: u32) {
    for word in words {
        word.start_ms += offset_ms;
        word.end_ms += offset_ms;
    }
}

/// Words grouped into lines (subtitle or lyric lines): a line ends at a
/// pause, at the end of a sentence or after `MAX_LINE_WORDS` words.
pub fn lines(words: &[Word]) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (i, word) in words.iter().enumerate() {
        let ends_sentence = word.text.ends_with(['.', '?', '!', '…']);
        let pause_after = words
            .get(i + 1)
            .is_none_or(|next| next.start_ms.saturating_sub(word.end_ms) >= LINE_PAUSE_MS);
        if ends_sentence || pause_after || i + 1 - start >= MAX_LINE_WORDS {
            lines.push(start..i + 1);
            start = i + 1;
        }
    }
    lines
}

#[cfg(test)]
#[path = "tests/transcript.rs"]
mod tests;
