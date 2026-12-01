//! Procedural motion of a clip: wiggle (handheld or impact shake), motion
//! blur from its own movement, echo trails and posterize time.

use serde::{Deserialize, Serialize};

use crate::{FrameIdx, Keyframed, Transform};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Motion {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wiggle: Option<Wiggle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion_blur: Option<MotionBlur>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<Echo>,
    /// Frames per second the clip is held at (choppy look).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posterize_fps: Option<f32>,
}

impl Motion {
    pub fn is_off(&self) -> bool {
        *self == Self::default()
    }

    /// `frame` held on the posterize grid, counted from `clip_start` so the
    /// first frame of the clip is always shown.
    pub fn posterized(&self, frame: FrameIdx, clip_start: FrameIdx, fps: f64) -> FrameIdx {
        let Some(hold) = self.posterize_fps.filter(|f| *f > 0.0) else {
            return frame;
        };
        let step = (fps / hold as f64).round().max(1.0) as FrameIdx;
        clip_start + (frame - clip_start).div_euclid(step) * step
    }
}

/// Smooth random movement added on top of the transform.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wiggle {
    /// Peak displacement, timeline pixels.
    pub position: f32,
    /// Peak rotation, degrees.
    pub rotation: f32,
    /// Peak zoom change: 0.05 = ±5%.
    pub zoom: f32,
    /// Oscillations per second.
    pub frequency: f32,
    pub seed: u32,
    /// Zooms in just enough that the moving frame never shows its edges.
    #[serde(default)]
    pub cover: bool,
    /// Intensity 0..1 over time, in source frames: beat pulses key it.
    pub amount: Keyframed<f32>,
}

impl Default for Wiggle {
    fn default() -> Self {
        Self {
            position: 18.0,
            rotation: 1.5,
            zoom: 0.0,
            frequency: 6.0,
            seed: 1,
            cover: true,
            amount: Keyframed::constant(1.0),
        }
    }
}

/// Presets of the Motion section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WigglePreset {
    Handheld,
    Shake,
    Earthquake,
    Drift,
}

impl WigglePreset {
    pub const ALL: [Self; 4] = [Self::Handheld, Self::Shake, Self::Earthquake, Self::Drift];

    pub fn wiggle(self, seed: u32) -> Wiggle {
        let (position, rotation, zoom, frequency) = match self {
            Self::Handheld => (10.0, 0.6, 0.0, 1.2),
            Self::Shake => (18.0, 1.5, 0.0, 6.0),
            Self::Earthquake => (45.0, 4.0, 0.03, 14.0),
            Self::Drift => (30.0, 2.0, 0.04, 0.35),
        };
        Wiggle {
            position,
            rotation,
            zoom,
            frequency,
            seed,
            ..Wiggle::default()
        }
    }
}

impl Wiggle {
    /// Adds the wiggle at `secs` from the clip start (`source_frame` for the
    /// amount keyframes) to `transform`; `frame_size` in timeline pixels.
    pub fn apply(
        &self,
        transform: &mut Transform,
        secs: f64,
        source_frame: f64,
        frame_size: (f32, f32),
    ) {
        let amount = self.amount.value_at_f(source_frame).max(0.0);
        let x = secs * self.frequency.max(0.0) as f64;
        let n = |channel: u32| fbm(self.seed, channel, x) * amount;
        transform.position[0] += self.position * n(0);
        transform.position[1] += self.position * n(1);
        transform.rotation += self.rotation * n(2);
        let zoom = 1.0 + self.zoom * n(3);
        let cover = if self.cover {
            self.cover_scale(frame_size)
        } else {
            1.0
        };
        transform.zoom[0] *= zoom * cover;
        transform.zoom[1] *= zoom * cover;
    }

    /// Zoom for which a frame moved and turned by the peaks still covers
    /// the output.
    pub fn cover_scale(&self, (w, h): (f32, f32)) -> f32 {
        let short = w.min(h).max(1.0);
        let long = w.max(h);
        let angle = self
            .rotation
            .abs()
            .to_radians()
            .min(std::f32::consts::FRAC_PI_4);
        let turn = angle.cos() + angle.sin() * long / short;
        (1.0 + 2.0 * self.position.abs() / short) * turn * (1.0 + self.zoom.abs())
    }
}

/// Blur along the clip's own movement during the shutter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MotionBlur {
    /// Shutter open time as a share of a frame (1 = 360°).
    pub shutter: f32,
    pub samples: u8,
}

impl Default for MotionBlur {
    fn default() -> Self {
        Self {
            shutter: 0.5,
            samples: 12,
        }
    }
}

/// Fading copies of the clip from earlier frames, under it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Echo {
    pub count: u8,
    /// Timeline frames between copies.
    pub delay: u16,
    /// Opacity of each copy relative to the next newer one.
    pub decay: f32,
}

impl Default for Echo {
    fn default() -> Self {
        Self {
            count: 3,
            delay: 2,
            decay: 0.55,
        }
    }
}

impl Echo {
    /// `(timeline frame, opacity)` of each copy, oldest first, never before
    /// `clip_start`.
    pub fn copies(&self, frame: FrameIdx, clip_start: FrameIdx) -> Vec<(FrameIdx, f32)> {
        (1..=self.count as i32)
            .rev()
            .map(|k| {
                (
                    frame - k as FrameIdx * self.delay.max(1) as FrameIdx,
                    self.decay.clamp(0.0, 1.0).powi(k),
                )
            })
            .filter(|(f, _)| *f >= clip_start)
            .collect()
    }
}

fn hash(seed: u32, channel: u32, i: i64) -> f32 {
    let mut x =
        (i as u64) ^ ((seed as u64) << 32) ^ (channel as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Value noise in -1..1, smooth in `x`.
pub fn noise(seed: u32, channel: u32, x: f64) -> f32 {
    let i = x.floor();
    let f = (x - i) as f32;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash(seed, channel, i as i64);
    let b = hash(seed, channel, i as i64 + 1);
    a + (b - a) * s
}

/// Two octaves of `noise`, still in -1..1.
pub fn fbm(seed: u32, channel: u32, x: f64) -> f32 {
    (0.7 * noise(seed, channel, x) + 0.3 * noise(seed, channel + 101, x * 2.0 + 17.3))
        .clamp(-1.0, 1.0)
}

#[cfg(test)]
#[path = "tests/motion.rs"]
mod tests;
