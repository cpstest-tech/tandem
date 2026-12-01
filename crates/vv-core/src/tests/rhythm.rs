use super::*;
use crate::{ClipId, ClipSource, Rational};

fn clip(start: FrameIdx, len: FrameIdx) -> Clip {
    Clip::from_source_range(
        ClipId(7),
        ClipSource::SolidColor,
        0,
        len,
        start,
        Rational::one(),
    )
}

#[test]
fn beat_envelope_rises_on_each_beat_and_rests_after() {
    let env = beat_envelope(&[10, 20, 30, 200], 0, 100, 1, 4);
    let frames: Vec<FrameIdx> = env.iter().map(|k| k.0).collect();
    assert_eq!(frames, [9, 10, 14, 19, 20, 24, 29, 30, 34]);
    assert_eq!(env[1].1, 1.0);
    assert_eq!(env[4].1, -1.0);
    assert!(
        env.iter()
            .filter(|k| k.1 == 0.0)
            .all(|k| k.2 == Interpolation::Hold)
    );
}

#[test]
fn beat_envelope_skips_beats_and_clamps_decay() {
    let env = beat_envelope(&[10, 13, 16, 19], 0, 100, 2, 20);
    let hits: Vec<FrameIdx> = env.iter().filter(|k| k.1 != 0.0).map(|k| k.0).collect();
    assert_eq!(hits, [10, 16]);
    assert!(env.iter().any(|k| k.0 == 15 && k.1 == 0.0));
}

#[test]
fn simplify_keeps_corners_and_drops_lines() {
    let points: Vec<(FrameIdx, f32)> = (0..=20)
        .map(|i| (i, if i <= 10 { i as f32 } else { 20.0 - i as f32 }))
        .collect();
    assert_eq!(
        simplify(&points, 0.01),
        vec![(0, 0.0), (10, 10.0), (20, 0.0)]
    );
}

#[test]
fn zoom_punch_scales_the_base_zoom() {
    let mut c = clip(100, 100);
    c.effects.transform.track_mut(TransformParam::ZoomX).default = 2.0;
    let env = beat_envelope(&[120], 100, 200, 1, 6);
    let effects = apply(&c, &env, Target::ZoomPunch, 1.0, true).unwrap();
    let zoom = effects.transform.track(TransformParam::ZoomX);
    assert_eq!(zoom.value_at(c.source_frame_at(119)), 2.0);
    assert!((zoom.value_at(c.source_frame_at(120)) - 2.5).abs() < 1e-5);
    assert_eq!(zoom.value_at(c.source_frame_at(126)), 2.0);
    assert!(effects.motion.motion_blur.is_some());
}

#[test]
fn flash_adds_the_effect_once_and_keys_its_first_param() {
    let c = clip(0, 100);
    let env = beat_envelope(&[10, 40], 0, 100, 1, 5);
    let effects = apply(&c, &env, Target::Flash, 2.0, false).unwrap();
    let mut again = c.clone();
    again.effects = effects;
    let effects = apply(&again, &env, Target::Flash, 2.0, false).unwrap();
    let flashes: Vec<_> = effects
        .assets
        .iter()
        .filter(|fx| fx.id == "effects/beat_flash")
        .collect();
    assert_eq!(flashes.len(), 1);
    assert_eq!(flashes[0].values_at(10)[0], 2.0);
    assert_eq!(flashes[0].values_at(30)[0], 0.0);
    assert!(effects.motion.motion_blur.is_none());
}

#[test]
fn shake_creates_a_wiggle_quiet_between_beats() {
    let c = clip(0, 100);
    let env = beat_envelope(&[50], 0, 100, 1, 8);
    let effects = apply(&c, &env, Target::Shake, 1.0, false).unwrap();
    let wiggle = effects.motion.wiggle.unwrap();
    assert_eq!(wiggle.amount.value_at(10), 0.0);
    assert_eq!(wiggle.amount.value_at(50), 1.0);
    assert_eq!(wiggle.amount.value_at(90), 0.0);
}

#[test]
fn levels_follow_the_music() {
    let c = clip(0, 50);
    let values: Vec<f32> = (0..50).map(|i| (i as f32 / 49.0)).collect();
    let env = level_envelope(0, &values, 0.01);
    assert_eq!(env.len(), 2);
    let effects = apply(&c, &env, Target::Opacity, 1.0, false).unwrap();
    let opacity = effects.transform.track(TransformParam::Opacity);
    assert_eq!(opacity.value_at(0), 100.0);
    assert!(opacity.value_at(49) < 1e-3);
    assert!(apply(&c, &Envelope::new(), Target::Opacity, 1.0, false).is_none());
}

#[test]
fn every_target_has_an_effect_or_moves_the_transform() {
    for target in Target::ALL {
        let asset = target.asset();
        assert_eq!(
            asset.is_some(),
            ASSET_IDS.iter().any(|id| Some(*id) == asset.map(|a| a.0))
        );
    }
}
