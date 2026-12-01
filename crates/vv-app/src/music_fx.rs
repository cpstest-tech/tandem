//! «Animate with the music» in the Beat window: the loudness of the
//! selected music clip, per frequency band, keyed onto the other selected
//! clips («Convert audio to keyframes»).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, mpsc};

use vv_audio::envelope::{Band, Envelope, EnvelopeFollower};
use vv_core::rhythm::{self, Target};
use vv_core::{CommandLabel, CompositeCommand, FrameIdx, SetClipValue, TimelineId, TrackKind};

use crate::auto_cut::SourceKey;
use crate::{VenturiApp, theme};

const SAMPLE_RATE: u32 = 22_050;

pub(crate) struct State {
    job: Option<Job>,
    results: HashMap<SourceKey, Result<Arc<Envelope>, String>>,
    band: Band,
    target: Target,
    strength: f32,
    motion_blur: bool,
    message: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            job: None,
            results: HashMap::new(),
            band: Band::Bass,
            target: Target::ZoomPunch,
            strength: 1.0,
            motion_blur: true,
            message: None,
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
}

struct Job {
    key: SourceKey,
    cancel: Arc<AtomicBool>,
    /// 0..=1000.
    progress: Arc<AtomicU32>,
    rx: mpsc::Receiver<Result<Envelope, String>>,
}

fn band_label(band: Band) -> std::borrow::Cow<'static, str> {
    match band {
        Band::All => t!("music_fx.band_all"),
        Band::Bass => t!("music_fx.band_bass"),
        Band::Mid => t!("music_fx.band_mid"),
        Band::High => t!("music_fx.band_high"),
    }
}

fn analyse(
    path: PathBuf,
    stream: usize,
    duration: f64,
    cancel: &AtomicBool,
    progress: &AtomicU32,
) -> Result<Envelope, String> {
    let mut follower = EnvelopeFollower::new(SAMPLE_RATE);
    let mut mono = Vec::new();
    let formats = vv_media::decode_audio_streams_streaming(
        &path,
        &[stream],
        Some(SAMPLE_RATE),
        |_, channels, chunk| {
            if cancel.load(Ordering::Relaxed) {
                return std::ops::ControlFlow::Break(());
            }
            let channels = usize::from(channels.max(1));
            mono.clear();
            mono.extend(
                chunk
                    .chunks_exact(channels)
                    .map(|f| f.iter().sum::<f32>() / channels as f32),
            );
            follower.push(&mono);
            progress.store(
                (follower.seconds() / duration.max(0.01) * 1000.0).min(999.0) as u32,
                Ordering::Relaxed,
            );
            std::ops::ControlFlow::Continue(())
        },
    )
    .map_err(|e| e.to_string())?;
    if cancel.load(Ordering::Relaxed) {
        return Err(t!("beat.cancelled").into_owned());
    }
    if formats.first().copied().flatten().is_none() {
        return Err(t!("beat.no_audio").into_owned());
    }
    Ok(follower.finish())
}

impl VenturiApp {
    pub(crate) fn poll_music_fx_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.music_fx.job else {
            return;
        };
        let result = match job.rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Disconnected) => Err("worker stopped".into()),
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
        };
        let job = self.music_fx.job.take().expect("checked above");
        if self.music_fx.results.len() >= 8 {
            self.music_fx.results.clear();
        }
        self.music_fx.results.insert(job.key, result.map(Arc::new));
    }

    pub(crate) fn cancel_music_fx_job(&mut self) {
        if let Some(job) = self.music_fx.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn music_fx_contents(&mut self, ui: &mut egui::Ui, timeline: TimelineId) {
        ui.separator();
        ui.label(egui::RichText::new(t!("music_fx.title")).strong());
        ui.weak(t!("music_fx.hint"));
        let Some(music) = self.beat_target(timeline) else {
            ui.weak(t!("beat.select_music"));
            return;
        };
        let tl = &self.session.project.timelines[timeline];
        let Some(clip) = tl.clip(music.0, music.1) else {
            return;
        };
        let Some(spec) = self.speech_source(timeline, clip) else {
            return;
        };
        let Some(key) = spec.key.clone().filter(|_| spec.error.is_none()) else {
            return;
        };
        if let Some(job) = &self.music_fx.job {
            ui.horizontal(|ui| {
                ui.add(
                    egui::ProgressBar::new(job.progress.load(Ordering::Relaxed) as f32 / 1000.0)
                        .show_percentage()
                        .desired_width(ui.available_width() - 80.0),
                );
                if ui.button(t!("beat.cancel")).clicked() {
                    job.cancel.store(true, Ordering::Relaxed);
                }
            });
            return;
        }
        let envelope = match self.music_fx.results.get(&key) {
            Some(Ok(envelope)) => Some(envelope.clone()),
            Some(Err(error)) => {
                ui.colored_label(theme::ERROR, error);
                None
            }
            None => None,
        };
        let Some(envelope) = envelope else {
            if ui.button(t!("music_fx.analyse")).clicked() {
                let cancel = Arc::new(AtomicBool::new(false));
                let progress = Arc::new(AtomicU32::new(0));
                let (tx, rx) = mpsc::channel();
                let ctx = ui.ctx().clone();
                let (path, stream, duration) = (spec.path.clone(), spec.stream, spec.duration);
                std::thread::spawn({
                    let cancel = cancel.clone();
                    let progress = progress.clone();
                    move || {
                        let _ = tx.send(analyse(path, stream, duration, &cancel, &progress));
                        ctx.request_repaint();
                    }
                });
                self.music_fx.job = Some(Job {
                    key,
                    cancel,
                    progress,
                    rx,
                });
            }
            return;
        };

        let state = &mut self.music_fx;
        ui.horizontal(|ui| {
            ui.label(t!("music_fx.band"));
            for band in Band::ALL {
                ui.selectable_value(&mut state.band, band, band_label(band));
            }
        });
        ui.horizontal(|ui| {
            ui.label(t!("music_fx.drives"));
            egui::ComboBox::from_id_salt("music_fx_target")
                .selected_text(crate::motion_ui::target_label(state.target))
                .show_ui(ui, |ui| {
                    for target in Target::ALL {
                        ui.selectable_value(
                            &mut state.target,
                            target,
                            crate::motion_ui::target_label(target),
                        );
                    }
                });
        });
        ui.add(
            egui::Slider::new(&mut state.strength, 0.1..=3.0)
                .text(t!("motion.strength"))
                .max_decimals(2),
        );
        if state.target.moves() {
            ui.checkbox(&mut state.motion_blur, t!("motion.with_blur"));
        }
        let curve = envelope.band(state.band);
        draw_curve(ui, curve);

        let fps = tl.fps.as_f64();
        let targets: Vec<(usize, vv_core::ClipId)> = self
            .timeline_state
            .selected
            .iter()
            .copied()
            .filter(|&(track, id)| {
                (track, id) != music
                    && tl
                        .tracks
                        .get(track)
                        .is_some_and(|t| t.kind == TrackKind::Video)
            })
            .collect();
        let label = t!("music_fx.apply", count = targets.len());
        if let Some(message) = &state.message {
            ui.weak(message);
        }
        if !ui
            .add_enabled(!targets.is_empty(), egui::Button::new(label))
            .clicked()
        {
            if targets.is_empty() {
                ui.weak(t!("music_fx.select_clips"));
            }
            return;
        }
        let mut commands: Vec<Box<dyn vv_core::Command>> = Vec::new();
        let span = clip.timeline_start..clip.timeline_end();
        for (track, id) in targets {
            let Some(target) = tl.clip(track, id) else {
                continue;
            };
            let start = target.timeline_start.max(span.start);
            let end = target.timeline_end().min(span.end);
            if end <= start {
                continue;
            }
            let values: Vec<f32> = (start..end)
                .map(|f: FrameIdx| {
                    let secs = spec.media_start
                        + (f - clip.timeline_start) as f64 / fps.max(1.0) * spec.media_speed;
                    envelope.at(state.band, secs)
                })
                .collect();
            let keys = rhythm::level_envelope(start, &values, 0.03);
            if let Some(effects) = rhythm::apply(
                target,
                &keys,
                state.target,
                state.strength,
                state.motion_blur,
            ) {
                commands.push(Box::new(SetClipValue::new(
                    timeline,
                    track,
                    id,
                    CommandLabel::MusicKeyframes,
                    effects,
                    |c| &mut c.effects,
                )));
            }
        }
        state.message = commands
            .is_empty()
            .then(|| t!("music_fx.no_overlap").into_owned());
        if !commands.is_empty() {
            self.session.history.do_command(
                &mut self.session.project,
                Box::new(CompositeCommand::new(
                    CommandLabel::MusicKeyframes,
                    commands,
                )),
            );
        }
    }
}

fn draw_curve(ui: &mut egui::Ui, curve: &[f32]) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    if curve.is_empty() {
        return;
    }
    let columns = rect.width().max(1.0) as usize;
    let points: Vec<egui::Pos2> = (0..columns)
        .map(|x| {
            let from = x * curve.len() / columns;
            let to = ((x + 1) * curve.len() / columns)
                .max(from + 1)
                .min(curve.len());
            let peak = curve[from.min(curve.len() - 1)..to]
                .iter()
                .copied()
                .fold(0.0f32, f32::max);
            egui::pos2(rect.left() + x as f32, rect.bottom() - peak * rect.height())
        })
        .collect();
    painter.add(egui::Shape::line(
        points,
        egui::Stroke::new(1.0, theme::ACCENT),
    ));
}
