//! «Lyrics» section of the Subtitles tab: song lyrics from an `.lrc`, aligned
//! onto the transcription of the song, or one line per few beats. They
//! become the subtitle words, so the templates style and animate them.

use std::path::PathBuf;
use std::sync::mpsc;

use vv_core::lyrics;
use vv_core::{CaptionWord, FrameIdx};

use crate::{VenturiApp, theme};

pub(crate) struct LyricsState {
    text: String,
    per_line: u8,
    pick: Option<mpsc::Receiver<Option<PathBuf>>>,
    note: Option<Result<String, String>>,
}

impl Default for LyricsState {
    fn default() -> Self {
        Self {
            text: String::new(),
            per_line: 4,
            pick: None,
            note: None,
        }
    }
}

impl VenturiApp {
    pub(crate) fn show_lyrics_section(&mut self, ui: &mut egui::Ui) {
        self.poll_lrc_pick();
        let Some(timeline) = self.timeline_id else {
            return;
        };
        ui.add_space(theme::SPACE_1);
        ui.weak(t!("lyrics.hint"));
        ui.add_space(theme::SPACE_2);
        if ui.button(t!("lyrics.import")).clicked() && self.subtitles.lyrics.pick.is_none() {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(
                    rfd::FileDialog::new()
                        .add_filter("LRC", &["lrc", "LRC", "txt"])
                        .pick_file(),
                );
            });
            self.subtitles.lyrics.pick = Some(rx);
        }
        ui.add_space(theme::SPACE_2);
        ui.add(
            egui::TextEdit::multiline(&mut self.subtitles.lyrics.text)
                .hint_text(t!("lyrics.paste_hint"))
                .desired_rows(8)
                .desired_width(f32::INFINITY),
        );
        let has_text = !self.subtitles.lyrics.text.trim().is_empty();
        let transcript: Vec<CaptionWord> = self
            .session
            .project
            .captions
            .get(&timeline)
            .map(|c| c.words.clone())
            .unwrap_or_default();
        let tl = &self.session.project.timelines[timeline];
        let fps = tl.fps;
        let beats_ms: Vec<u32> = vv_core::beat_sync::beat_frames(tl)
            .into_iter()
            .map(|f| frame_ms(f, fps))
            .collect();

        ui.add_space(theme::SPACE_2);
        let mut words = None;
        if ui
            .add_enabled(
                has_text && !transcript.is_empty(),
                egui::Button::new(t!("lyrics.align")),
            )
            .on_disabled_hover_text(t!("lyrics.align_needs"))
            .clicked()
        {
            words = Some(lyrics::align(&self.subtitles.lyrics.text, &transcript));
        }
        ui.horizontal(|ui| {
            let clicked = ui
                .add_enabled(
                    has_text && !beats_ms.is_empty(),
                    egui::Button::new(t!("lyrics.on_beats")),
                )
                .on_disabled_hover_text(t!("lyrics.on_beats_needs"))
                .clicked();
            for n in [1_u8, 2, 4, 8] {
                ui.selectable_value(&mut self.subtitles.lyrics.per_line, n, n.to_string());
            }
            if clicked {
                words = Some(lyrics::on_beats(
                    &self.subtitles.lyrics.text,
                    &beats_ms,
                    usize::from(self.subtitles.lyrics.per_line),
                ));
            }
        });
        match &self.subtitles.lyrics.note {
            Some(Ok(text)) => {
                ui.weak(text);
            }
            Some(Err(text)) => {
                ui.colored_label(theme::ERROR, text);
            }
            None => {}
        }
        if let Some(words) = words {
            self.apply_lyric_words(words);
        }
    }

    fn apply_lyric_words(&mut self, words: Vec<CaptionWord>) {
        if words.is_empty() {
            self.subtitles.lyrics.note = Some(Err(t!("lyrics.nothing").into_owned()));
            return;
        }
        let count = words.len();
        self.edit_caption_words(|current| *current = words);
        self.subtitles.lyrics.note = Some(Ok(t!("lyrics.done", count = count).into_owned()));
    }

    fn poll_lrc_pick(&mut self) {
        let Some(rx) = &self.subtitles.lyrics.pick else {
            return;
        };
        let picked = match rx.try_recv() {
            Ok(picked) => picked,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        self.subtitles.lyrics.pick = None;
        let Some(path) = picked else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) => {
                self.subtitles.lyrics.note = Some(Err(e.to_string()));
                return;
            }
        };
        let lines = lyrics::parse_lrc(&text);
        if lines.is_empty() {
            // Untimed lyrics: they go to the box, to align or lay on beats.
            self.subtitles.lyrics.text = text;
            return;
        }
        self.subtitles.lyrics.text = lines
            .iter()
            .map(|l| l.text.as_str())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        let (offset_ms, speed) = self.song_placement();
        let words = lyrics::lines_to_words(&lines)
            .into_iter()
            .map(|w| CaptionWord {
                start_ms: place(w.start_ms, offset_ms, speed),
                end_ms: place(w.end_ms, offset_ms, speed),
                text: w.text,
            })
            .filter(|w| w.end_ms > w.start_ms)
            .collect();
        self.apply_lyric_words(words);
    }

    /// Where song time 0 falls on the timeline (ms, may be negative) and the
    /// playback speed: from the selected music clip, else the timeline start.
    fn song_placement(&self) -> (i64, f64) {
        let Some(timeline) = self.timeline_id else {
            return (0, 1.0);
        };
        let tl = &self.session.project.timelines[timeline];
        let Some((track, id)) = self.beat_target(timeline) else {
            return (0, 1.0);
        };
        let Some(clip) = tl.clip(track, id) else {
            return (0, 1.0);
        };
        let Some(spec) = self.speech_source(timeline, clip) else {
            return (0, 1.0);
        };
        let speed = spec.media_speed.max(1e-6);
        let clip_ms = frame_ms(clip.timeline_start, tl.fps) as f64;
        (
            (clip_ms - spec.media_start * 1000.0 / speed).round() as i64,
            speed,
        )
    }
}

fn frame_ms(frame: FrameIdx, fps: vv_core::Rational) -> u32 {
    (frame.max(0) as f64 * 1000.0 / fps.as_f64().max(1e-9)).round() as u32
}

fn place(song_ms: u32, offset_ms: i64, speed: f64) -> u32 {
    (offset_ms + (song_ms as f64 / speed).round() as i64).max(0) as u32
}
