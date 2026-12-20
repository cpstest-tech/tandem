//! Loudness over time per frequency band, for animating with the music
//! («Convert audio to keyframes»): fed mono chunks, it gives one value per
//! `RATE`-th of a second, normalized 0..1 per band.

use crate::filter::Biquad;

/// Envelope values per second.
pub const RATE: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Band {
    All,
    Bass,
    Mid,
    High,
}

impl Band {
    pub const ALL: [Self; 4] = [Self::All, Self::Bass, Self::Mid, Self::High];

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Envelope {
    /// One curve per `Band`, `RATE` values per second from the media start.
    bands: [Vec<f32>; 4],
}

impl Envelope {
    pub fn band(&self, band: Band) -> &[f32] {
        &self.bands[band.index()]
    }

    /// Value of `band` at `secs` from the media start, interpolated.
    pub fn at(&self, band: Band, secs: f64) -> f32 {
        let curve = self.band(band);
        if curve.is_empty() {
            return 0.0;
        }
        let x = (secs * RATE).max(0.0);
        let i = (x.floor() as usize).min(curve.len() - 1);
        let next = (i + 1).min(curve.len() - 1);
        let t = (x - i as f64).clamp(0.0, 1.0) as f32;
        curve[i] + (curve[next] - curve[i]) * t
    }
}

pub struct EnvelopeFollower {
    low: Biquad,
    high: Biquad,
    low_z: [f32; 2],
    high_z: [f32; 2],
    /// Squares summed in the current window, per band.
    sums: [f64; 4],
    count: usize,
    window: usize,
    raw: [Vec<f32>; 4],
}

impl EnvelopeFollower {
    pub fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.max(1) as f32;
        Self {
            low: Biquad::butterworth(150.0, rate, false),
            high: Biquad::butterworth(4000.0, rate, true),
            low_z: [0.0; 2],
            high_z: [0.0; 2],
            sums: [0.0; 4],
            count: 0,
            window: ((rate as f64 / RATE).round() as usize).max(1),
            raw: Default::default(),
        }
    }

    pub fn push(&mut self, mono: &[f32]) {
        for &x in mono {
            let bass = self.low.tick(&mut self.low_z, x);
            let high = self.high.tick(&mut self.high_z, x);
            let mid = x - bass - high;
            for (sum, v) in self.sums.iter_mut().zip([x, bass, mid, high]) {
                *sum += (v * v) as f64;
            }
            self.count += 1;
            if self.count == self.window {
                self.flush();
            }
        }
    }

    pub fn seconds(&self) -> f64 {
        self.raw[0].len() as f64 / RATE
    }

    fn flush(&mut self) {
        let n = self.count.max(1) as f64;
        for (curve, sum) in self.raw.iter_mut().zip(&mut self.sums) {
            curve.push((*sum / n).sqrt() as f32);
            *sum = 0.0;
        }
        self.count = 0;
    }

    /// Smoothed (fast attack, slower release) and normalized per band to
    /// its 98th percentile, so a single spike does not flatten the rest.
    pub fn finish(mut self) -> Envelope {
        if self.count > 0 {
            self.flush();
        }
        let mut bands: [Vec<f32>; 4] = Default::default();
        for (out, raw) in bands.iter_mut().zip(self.raw) {
            *out = normalize(&smooth(&raw, 0.6, 0.12));
        }
        Envelope { bands }
    }
}

/// One-pole follower: `attack` and `release` are the shares of the gap
/// closed per step.
fn smooth(values: &[f32], attack: f32, release: f32) -> Vec<f32> {
    let mut level = 0.0f32;
    values
        .iter()
        .map(|&v| {
            let k = if v > level { attack } else { release };
            level += (v - level) * k;
            level
        })
        .collect()
}

fn normalize(values: &[f32]) -> Vec<f32> {
    let mut sorted: Vec<f32> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return values.to_vec();
    }
    sorted.sort_by(f32::total_cmp);
    let top = sorted[((sorted.len() - 1) as f32 * 0.98) as usize];
    if top <= 1e-6 {
        return vec![0.0; values.len()];
    }
    values.iter().map(|v| (v / top).clamp(0.0, 1.0)).collect()
}

#[cfg(test)]
#[path = "tests/envelope.rs"]
mod tests;
