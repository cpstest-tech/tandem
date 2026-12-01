//! «Motion» and «On the beat» sections of the Animation tab: wiggle, motion
//! blur, echo and posterize time of the clip, and pulses keyed on the beat
//! markers.

use std::borrow::Cow;

use vv_core::motion::{Echo, Motion, MotionBlur, WigglePreset};
use vv_core::rhythm::{self, Target};
use vv_core::{CommandLabel, FrameIdx, Interpolation, Keyframed, SetClipValue};

use crate::properties_panel::{
    BoxedCommand, RowKeyframe, param_row, section_header, slider_field, title_section_header,
};
use crate::{PanelTarget, VenturiApp};

pub(crate) struct State {
    target: Target,
    strength: f32,
    decay: f32,
    every: u8,
    motion_blur: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            target: Target::ZoomPunch,
            strength: 1.0,
            decay: 6.0,
            every: 1,
            motion_blur: true,
        }
    }
}

pub(crate) fn target_label(target: Target) -> Cow<'static, str> {
    match target {
        Target::ZoomPunch => t!("motion.target_zoom"),
        Target::Spin => t!("motion.target_spin"),
        Target::Shake => t!("motion.target_shake"),
        Target::Flash => t!("motion.target_flash"),
        Target::ZoomBlur => t!("motion.target_zoom_blur"),
        Target::RgbSplit => t!("motion.target_rgb_split"),
        Target::Glow => t!("motion.target_glow"),
        Target::Opacity => t!("motion.target_opacity"),
    }
}

fn preset_label(preset: WigglePreset) -> Cow<'static, str> {
    match preset {
        WigglePreset::Handheld => t!("motion.preset_handheld"),
        WigglePreset::Shake => t!("motion.preset_shake"),
        WigglePreset::Earthquake => t!("motion.preset_earthquake"),
        WigglePreset::Drift => t!("motion.preset_drift"),
    }
}

/// A row with a slider and no keyframes; `true` if changed or reset.
fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
    default: f32,
) -> bool {
    let speed = ((range.end() - range.start()) / 200.0) as f64;
    let row = param_row(ui, label, None, |ui| {
        slider_field(ui, value, range, speed, decimals)
    });
    if row.reset {
        *value = default;
    }
    row.changed || row.reset
}

impl VenturiApp {
    /// Returns the timeline frame a keyframe arrow asks for.
    pub(crate) fn show_motion_section(
        &mut self,
        ui: &mut egui::Ui,
        targets: &[PanelTarget],
        pending: &mut Vec<BoxedCommand>,
    ) -> Option<FrameIdx> {
        let primary = targets.first()?;
        let clip = self.session.project.timelines[primary.timeline]
            .clip(primary.track_index, primary.clip_id)?;
        let before = clip.effects.motion.clone();
        let (clip_start, clip_end) = (clip.timeline_start, clip.timeline_end());
        let to_timeline = |source: FrameIdx| clip.timeline_frame_at(source);
        let reachable = |f: &FrameIdx| (clip_start..clip_end).contains(&to_timeline(*f));
        let frame = primary.source_frame;
        let mut motion = before.clone();
        let mut goto = None;

        ui.add_space(6.0);
        let (open, reset) = section_header(ui, &t!("motion.title"), true);
        if reset {
            motion = Motion::default();
        }
        if open {
            let mut on = motion.wiggle.is_some();
            if title_section_header(ui, &t!("motion.wiggle"), &mut on) {
                motion.wiggle = None;
            } else if on != motion.wiggle.is_some() {
                motion.wiggle = on.then(|| WigglePreset::Shake.wiggle(primary.clip_id.0 as u32));
            }
            if let Some(wiggle) = &mut motion.wiggle {
                ui.horizontal_wrapped(|ui| {
                    for preset in WigglePreset::ALL {
                        if ui.small_button(preset_label(preset)).clicked() {
                            let (amount, cover) = (wiggle.amount.clone(), wiggle.cover);
                            *wiggle = vv_core::motion::Wiggle {
                                amount,
                                cover,
                                ..preset.wiggle(wiggle.seed)
                            };
                        }
                    }
                });
                slider_row(
                    ui,
                    &t!("motion.position"),
                    &mut wiggle.position,
                    0.0..=200.0,
                    1,
                    18.0,
                );
                slider_row(
                    ui,
                    &t!("motion.rotation"),
                    &mut wiggle.rotation,
                    0.0..=30.0,
                    1,
                    1.5,
                );
                let mut zoom = wiggle.zoom * 100.0;
                if slider_row(ui, &t!("motion.zoom"), &mut zoom, 0.0..=30.0, 1, 0.0) {
                    wiggle.zoom = zoom / 100.0;
                }
                slider_row(
                    ui,
                    &t!("motion.frequency"),
                    &mut wiggle.frequency,
                    0.1..=30.0,
                    1,
                    6.0,
                );

                let mut amount = wiggle.amount.value_at(frame) * 100.0;
                let keyframe = RowKeyframe::of(&wiggle.amount, frame, &reachable);
                let row = param_row(ui, &t!("motion.amount"), Some(keyframe), |ui| {
                    slider_field(ui, &mut amount, 0.0..=200.0, 0.5, 0)
                });
                if row.reset {
                    wiggle.amount = Keyframed::constant(1.0);
                } else if row.toggled_keyframe {
                    if keyframe.on_keyframe {
                        wiggle.amount.remove_at(frame);
                    } else {
                        wiggle
                            .amount
                            .upsert(frame, amount / 100.0, Interpolation::Linear);
                    }
                } else if row.changed {
                    if wiggle.amount.is_constant() {
                        wiggle.amount.default = amount / 100.0;
                    } else {
                        wiggle
                            .amount
                            .upsert(frame, amount / 100.0, Interpolation::Linear);
                    }
                }
                if let Some(source) = row.goto {
                    goto = Some(to_timeline(source));
                }
                ui.horizontal(|ui| {
                    ui.checkbox(&mut wiggle.cover, t!("motion.cover"))
                        .on_hover_text(t!("motion.cover_hint"));
                    if ui.small_button(t!("motion.new_seed")).clicked() {
                        wiggle.seed = wiggle
                            .seed
                            .wrapping_mul(747_796_405)
                            .wrapping_add(2_891_336_453);
                    }
                });
            }

            ui.add_space(4.0);
            let mut on = motion.motion_blur.is_some();
            if title_section_header(ui, &t!("motion.blur"), &mut on) {
                motion.motion_blur = None;
            } else if on != motion.motion_blur.is_some() {
                motion.motion_blur = on.then(MotionBlur::default);
            }
            if let Some(blur) = &mut motion.motion_blur {
                ui.weak(t!("motion.blur_hint"));
                let mut shutter = blur.shutter * 100.0;
                if slider_row(
                    ui,
                    &t!("motion.shutter"),
                    &mut shutter,
                    0.0..=200.0,
                    0,
                    50.0,
                ) {
                    blur.shutter = shutter / 100.0;
                }
                let mut samples = blur.samples as f32;
                if slider_row(ui, &t!("motion.samples"), &mut samples, 4.0..=32.0, 0, 12.0) {
                    blur.samples = samples.round() as u8;
                }
            }

            ui.add_space(4.0);
            let mut on = motion.echo.is_some();
            if title_section_header(ui, &t!("motion.echo"), &mut on) {
                motion.echo = None;
            } else if on != motion.echo.is_some() {
                motion.echo = on.then(Echo::default);
            }
            if let Some(echo) = &mut motion.echo {
                let mut count = echo.count as f32;
                if slider_row(ui, &t!("motion.echo_count"), &mut count, 1.0..=8.0, 0, 3.0) {
                    echo.count = count.round() as u8;
                }
                let mut delay = echo.delay as f32;
                if slider_row(ui, &t!("motion.echo_delay"), &mut delay, 1.0..=30.0, 0, 2.0) {
                    echo.delay = delay.round() as u16;
                }
                let mut decay = echo.decay * 100.0;
                if slider_row(
                    ui,
                    &t!("motion.echo_decay"),
                    &mut decay,
                    5.0..=95.0,
                    0,
                    55.0,
                ) {
                    echo.decay = decay / 100.0;
                }
            }

            ui.add_space(4.0);
            let mut on = motion.posterize_fps.is_some();
            if title_section_header(ui, &t!("motion.posterize"), &mut on) {
                motion.posterize_fps = None;
            } else if on != motion.posterize_fps.is_some() {
                motion.posterize_fps = on.then_some(8.0);
            }
            if let Some(fps) = &mut motion.posterize_fps {
                slider_row(ui, &t!("motion.posterize_fps"), fps, 1.0..=30.0, 0, 8.0);
            }
        }
        if motion != before {
            for t in targets {
                pending.push(Box::new(SetClipValue::new(
                    t.timeline,
                    t.track_index,
                    t.clip_id,
                    CommandLabel::ClipMotion,
                    motion.clone(),
                    |c| &mut c.effects.motion,
                )));
            }
        }
        goto
    }

    /// Pulses on the beat markers, written as keyframes on each target clip.
    pub(crate) fn show_beat_pulse_section(
        &mut self,
        ui: &mut egui::Ui,
        targets: &[PanelTarget],
        pending: &mut Vec<BoxedCommand>,
    ) {
        let Some(primary) = targets.first() else {
            return;
        };
        ui.add_space(6.0);
        let (open, _) = section_header(ui, &t!("motion.beat_title"), false);
        if !open {
            return;
        }
        let tl = &self.session.project.timelines[primary.timeline];
        let beats = vv_core::beat_sync::beat_frames(tl);
        if beats.is_empty() {
            ui.weak(t!("motion.beat_none"));
            if ui.button(t!("motion.beat_open")).clicked() {
                self.beat.open = true;
            }
            return;
        }
        let state = &mut self.motion;
        egui::ComboBox::from_id_salt("beat_pulse_target")
            .selected_text(target_label(state.target))
            .show_ui(ui, |ui| {
                for target in Target::ALL {
                    ui.selectable_value(&mut state.target, target, target_label(target));
                }
            });
        slider_row(
            ui,
            &t!("motion.strength"),
            &mut state.strength,
            0.1..=3.0,
            2,
            1.0,
        );
        slider_row(
            ui,
            &t!("motion.decay"),
            &mut state.decay,
            1.0..=30.0,
            0,
            6.0,
        );
        ui.horizontal(|ui| {
            ui.label(t!("beat.every"));
            for n in [1_u8, 2, 4] {
                ui.selectable_value(&mut state.every, n, n.to_string());
            }
        });
        if state.target.moves() {
            ui.checkbox(&mut state.motion_blur, t!("motion.with_blur"));
        }
        let label = t!("motion.beat_apply", count = targets.len());
        if !ui.button(label).clicked() {
            return;
        }
        let mut applied = 0;
        for t in targets {
            let Some(clip) = tl.clip(t.track_index, t.clip_id) else {
                continue;
            };
            let envelope = rhythm::beat_envelope(
                &beats,
                clip.timeline_start,
                clip.timeline_end(),
                usize::from(state.every),
                state.decay.round() as FrameIdx,
            );
            let Some(effects) = rhythm::apply(
                clip,
                &envelope,
                state.target,
                state.strength,
                state.motion_blur,
            ) else {
                continue;
            };
            applied += 1;
            pending.push(Box::new(SetClipValue::new(
                t.timeline,
                t.track_index,
                t.clip_id,
                CommandLabel::MusicKeyframes,
                effects,
                |c| &mut c.effects,
            )));
        }
        if applied == 0 {
            self.toast(t!("motion.beat_no_hits"));
        }
    }
}
