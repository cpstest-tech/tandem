//! Animation driven by the music: a pulse on every beat marker, or a curve
//! following the loudness of the track, written as keyframes on one
//! property of a clip so they stay editable.

use crate::motion::{MotionBlur, Wiggle, WigglePreset};
use crate::{
    AssetFx, Clip, EffectStack, FrameIdx, Interpolation, Keyframed, TransformParam, easing::Easing,
};

/// The property the music drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    ZoomPunch,
    Spin,
    Shake,
    Flash,
    ZoomBlur,
    RgbSplit,
    Glow,
    Opacity,
}

impl Target {
    pub const ALL: [Self; 8] = [
        Self::ZoomPunch,
        Self::Spin,
        Self::Shake,
        Self::Flash,
        Self::ZoomBlur,
        Self::RgbSplit,
        Self::Glow,
        Self::Opacity,
    ];

    /// The library effect it keys (parameter 0) and that parameter's value
    /// at full strength.
    pub fn asset(self) -> Option<(&'static str, f32)> {
        match self {
            Self::Flash => Some(("effects/beat_flash", 1.0)),
            Self::ZoomBlur => Some(("effects/zoom_blur", 0.35)),
            Self::RgbSplit => Some(("effects/chromatic", 0.02)),
            Self::Glow => Some(("effects/glow", 1.5)),
            _ => None,
        }
    }

    /// Whether the clip's own movement makes it, so motion blur helps.
    pub fn moves(self) -> bool {
        matches!(self, Self::ZoomPunch | Self::Spin | Self::Shake)
    }
}

/// Library effects `Target` adds: the app checks they exist.
pub const ASSET_IDS: [&str; 4] = [
    "effects/beat_flash",
    "effects/zoom_blur",
    "effects/chromatic",
    "effects/glow",
];

/// Intensity over time: `(timeline frame, value, interpolation to the
/// next)`. A negative value turns the other way (`Spin`).
pub type Envelope = Vec<(FrameIdx, f32, Interpolation)>;

/// A pulse per beat in `beats` inside `[start, end)`, every `every`-th one:
/// full at the beat, back to rest after `decay` frames (or before the next
/// pulse). Alternating sign.
pub fn beat_envelope(
    beats: &[FrameIdx],
    start: FrameIdx,
    end: FrameIdx,
    every: usize,
    decay: FrameIdx,
) -> Envelope {
    let hits: Vec<FrameIdx> = beats
        .iter()
        .copied()
        .filter(|b| (start..end).contains(b))
        .step_by(every.max(1))
        .collect();
    let mut envelope = Envelope::new();
    for (i, &hit) in hits.iter().enumerate() {
        let next = hits.get(i + 1).copied().unwrap_or(end);
        let rest = (hit + decay.max(1)).min(next - 1).max(hit + 1);
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        if hit > start && envelope.last().is_none_or(|(f, _, _)| *f < hit - 1) {
            envelope.push((hit - 1, 0.0, Interpolation::Hold));
        }
        envelope.push((hit, sign, Interpolation::Curve(Easing::CubicOut)));
        envelope.push((rest, 0.0, Interpolation::Hold));
    }
    envelope.dedup_by_key(|k| k.0);
    envelope
}

/// `values` (one per timeline frame from `start`) as an envelope with as
/// few keyframes as keep it within `tolerance`.
pub fn level_envelope(start: FrameIdx, values: &[f32], tolerance: f32) -> Envelope {
    let points: Vec<(FrameIdx, f32)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| (start + i as FrameIdx, *v))
        .collect();
    simplify(&points, tolerance)
        .into_iter()
        .map(|(f, v)| (f, v, Interpolation::Linear))
        .collect()
}

/// Ramer–Douglas–Peucker on a curve sampled at increasing frames.
pub fn simplify(points: &[(FrameIdx, f32)], tolerance: f32) -> Vec<(FrameIdx, f32)> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (fa, va) = points[a];
        let (fb, vb) = points[b];
        let span = (fb - fa).max(1) as f32;
        let mut worst = (0.0f32, a);
        for (i, &(f, v)) in points.iter().enumerate().take(b).skip(a + 1) {
            let line = va + (vb - va) * (f - fa) as f32 / span;
            let error = (v - line).abs();
            if error > worst.0 {
                worst = (error, i);
            }
        }
        if worst.0 > tolerance {
            keep[worst.1] = true;
            stack.push((a, worst.1));
            stack.push((worst.1, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

/// `clip`'s effects with `target` keyed along `envelope` at `strength`
/// (1 = the usual look). Keyframes of that property inside the envelope's
/// span are replaced. `motion_blur` also turns on the clip's motion blur
/// for the targets that move it.
pub fn apply(
    clip: &Clip,
    envelope: &Envelope,
    target: Target,
    strength: f32,
    motion_blur: bool,
) -> Option<EffectStack> {
    let (first, last) = (envelope.first()?.0, envelope.last()?.0);
    let span = clip.source_frame_at(first)..=clip.source_frame_at(last);
    let keys: Vec<(FrameIdx, f32, Interpolation)> = envelope
        .iter()
        .map(|(f, v, i)| (clip.source_frame_at(*f), *v, *i))
        .collect();
    let mut effects = clip.effects.clone();
    let write = |track: &mut Keyframed<f32>, value: &dyn Fn(f32, f32) -> f32| {
        let original = track.clone();
        let inside: Vec<FrameIdx> = track
            .keyframes()
            .iter()
            .map(|k| k.0)
            .filter(|f| span.contains(f))
            .collect();
        for f in inside {
            track.remove_at(f);
        }
        for (frame, v, interpolation) in &keys {
            track.upsert(*frame, value(original.value_at(*frame), *v), *interpolation);
        }
    };
    match target {
        Target::ZoomPunch => {
            for param in [TransformParam::ZoomX, TransformParam::ZoomY] {
                write(effects.transform.track_mut(param), &|base, v| {
                    base * (1.0 + 0.25 * strength * v.abs())
                });
            }
        }
        Target::Spin => write(
            effects.transform.track_mut(TransformParam::Rotation),
            &|base, v| base + 12.0 * strength * v,
        ),
        Target::Opacity => write(
            effects.transform.track_mut(TransformParam::Opacity),
            &|base, v| base * (1.0 - (strength * v.abs()).clamp(0.0, 1.0)),
        ),
        Target::Shake => {
            let wiggle = effects.motion.wiggle.get_or_insert_with(|| Wiggle {
                amount: Keyframed::constant(0.0),
                ..WigglePreset::Shake.wiggle(clip.id.0 as u32)
            });
            write(&mut wiggle.amount, &|_, v| strength * v.abs());
        }
        Target::Flash | Target::ZoomBlur | Target::RgbSplit | Target::Glow => {
            let (id, full) = target.asset()?;
            let index = match effects.assets.iter().position(|fx| fx.id == id) {
                Some(index) => index,
                None => {
                    effects.assets.push(AssetFx::new(id, vec![0.0]));
                    effects.assets.len() - 1
                }
            };
            let fx = &mut effects.assets[index];
            if fx.keys.is_empty() {
                fx.keys.push(None);
            }
            let rest = fx.params.first().copied().unwrap_or(0.0);
            let track = fx.keys[0].get_or_insert_with(|| Keyframed::constant(rest));
            write(track, &|_, v| full * strength * v.abs());
        }
    }
    if motion_blur && target.moves() && effects.motion.motion_blur.is_none() {
        effects.motion.motion_blur = Some(MotionBlur::default());
    }
    Some(effects)
}

#[cfg(test)]
#[path = "tests/rhythm.rs"]
mod tests;
