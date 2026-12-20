use super::*;
use crate::{AssetFx, Interpolation, Lerp};

#[test]
fn noise_is_bounded_and_continuous() {
    let mut previous = fbm(7, 0, 0.0);
    for i in 1..4000 {
        let x = i as f64 * 0.01;
        let v = fbm(7, 0, x);
        assert!((-1.0..=1.0).contains(&v));
        assert!((v - previous).abs() < 0.1, "jump at {x}");
        previous = v;
    }
}

#[test]
fn noise_depends_on_seed_and_channel() {
    let a: Vec<f32> = (0..32).map(|i| noise(1, 0, i as f64 * 0.37)).collect();
    let b: Vec<f32> = (0..32).map(|i| noise(2, 0, i as f64 * 0.37)).collect();
    let c: Vec<f32> = (0..32).map(|i| noise(1, 1, i as f64 * 0.37)).collect();
    assert_ne!(a, b);
    assert_ne!(a, c);
}

#[test]
fn wiggle_with_no_amount_only_covers() {
    let wiggle = Wiggle {
        amount: Keyframed::constant(0.0),
        ..Wiggle::default()
    };
    let mut t = Transform::default();
    wiggle.apply(&mut t, 1.3, 30.0, (1920.0, 1080.0));
    assert_eq!(t.position, [0.0, 0.0]);
    assert_eq!(t.rotation, 0.0);
    assert!(t.zoom[0] > 1.0 && t.zoom[0] == t.zoom[1]);
}

#[test]
fn wiggle_stays_within_its_peaks() {
    let wiggle = Wiggle {
        cover: false,
        ..WigglePreset::Earthquake.wiggle(3)
    };
    for i in 0..300 {
        let mut t = Transform::default();
        wiggle.apply(&mut t, i as f64 / 30.0, i as f64, (1920.0, 1080.0));
        assert!(t.position[0].abs() <= wiggle.position + 1e-3);
        assert!(t.rotation.abs() <= wiggle.rotation + 1e-3);
        assert!((t.zoom[0] - 1.0).abs() <= wiggle.zoom + 1e-4);
    }
}

#[test]
fn cover_scale_grows_with_the_peaks() {
    let small = WigglePreset::Handheld
        .wiggle(1)
        .cover_scale((1920.0, 1080.0));
    let big = WigglePreset::Earthquake
        .wiggle(1)
        .cover_scale((1920.0, 1080.0));
    assert!(small > 1.0 && big > small);
}

#[test]
fn posterize_holds_frames_from_the_clip_start() {
    let motion = Motion {
        posterize_fps: Some(10.0),
        ..Motion::default()
    };
    let held: Vec<_> = (100..109)
        .map(|f| motion.posterized(f, 100, 30.0))
        .collect();
    assert_eq!(held, [100, 100, 100, 103, 103, 103, 106, 106, 106]);
    assert_eq!(Motion::default().posterized(105, 100, 30.0), 105);
}

#[test]
fn echo_copies_fade_and_stay_in_the_clip() {
    let echo = Echo {
        count: 3,
        delay: 4,
        decay: 0.5,
    };
    assert_eq!(echo.copies(110, 100), vec![(102, 0.25), (106, 0.5)]);
    assert!(echo.copies(100, 100).is_empty());
}

#[test]
fn motion_off_is_not_saved() {
    let stack = crate::EffectStack::default();
    let saved = ron::to_string(&stack).unwrap();
    assert!(!saved.contains("motion"));
    let mut wiggled = stack.clone();
    wiggled.motion.wiggle = Some(Wiggle::default());
    let saved = ron::to_string(&wiggled).unwrap();
    let loaded: crate::EffectStack = ron::from_str(&saved).unwrap();
    assert_eq!(loaded.motion, wiggled.motion);
}

#[test]
fn keyframed_value_at_f_interpolates_between_frames() {
    let mut k = Keyframed::constant(0.0f32);
    k.upsert(0, 0.0, Interpolation::Linear);
    k.upsert(10, 10.0, Interpolation::Linear);
    assert_eq!(k.value_at_f(3.0), 3.0);
    assert!((k.value_at_f(3.5) - 3.5).abs() < 1e-5);
    assert_eq!(Keyframed::constant(2.0f32).value_at_f(4.7), 2.0);
    assert_eq!(f32::lerp(&1.0, &3.0, 0.5), 2.0);
}

#[test]
fn asset_params_animate_and_return_static() {
    let mut fx = AssetFx::new("effects/flash", vec![1.0, 2.0]);
    fx.set_value(0, 10, 0.5, false);
    assert_eq!(fx.values_at(0), vec![0.5, 2.0]);
    fx.set_value(0, 10, 0.0, true);
    fx.set_value(0, 20, 1.0, false);
    assert_eq!(fx.values_at(15)[0], 0.5);
    assert_eq!(fx.values_at(15)[1], 2.0);
    fx.remove_key(0, 10);
    fx.remove_key(0, 20);
    assert!(fx.keys.is_empty());
    assert_eq!(fx.values_at(0), vec![1.0, 2.0]);
}
