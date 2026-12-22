//! Gain-relative track descriptors. All scores are heuristics in [0, 1].

use crate::{Report, SILENCE_PEAK};

/// Equal-duration sections in a track's level contour.
pub const SECTIONS: usize = 16;

/// Describes how a track sounds. These values do not measure musical quality.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct Metrics {
    /// Sustained level, attack activity, pulse speed and brightness.
    pub energy: f64,
    /// Log-scaled spectral centroid, saturating at 8 kHz.
    pub brightness: f64,
    /// Power fraction below 250 Hz, including DC.
    pub bass: f64,
    /// Spread across spectral bands and attack activity.
    pub density: f64,
    /// Pulse regularity weighted by how much of the track it covers.
    pub rhythm: f64,
    /// Short-term RMS variation relative to the strongest block.
    pub dynamics: f64,
    /// Pitch-class diversity and short-term level changes.
    pub complexity: f64,
    /// Difference between the loudest and quietest sections.
    pub contrast: f64,
    /// Section RMS levels in playback order, normalized to the loudest.
    pub level_contour: [f64; SECTIONS],
}

/// Retain one power sum per ~100 ms, never the original sample stream.
pub(crate) struct Levels {
    width: u64,
    count: u64,
    sum: f64,
    blocks: Vec<f64>,
}

impl Levels {
    pub(crate) fn new(rate: u32) -> Self {
        Self {
            width: u64::from(rate).div_ceil(10),
            count: 0,
            sum: 0.0,
            blocks: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, power: f64) {
        self.sum += power;
        self.count += 1;
        if self.count == self.width {
            self.blocks.push(self.sum);
            self.sum = 0.0;
            self.count = 0;
        }
    }

    pub(crate) fn finish(mut self, report: &Report, attacks: usize) -> Metrics {
        if report.peak <= SILENCE_PEAK {
            return Metrics::default();
        }
        if self.count != 0 {
            self.blocks.push(self.sum);
        }

        let mut contour = [0.0; SECTIONS];
        let frames = report.frames as f64;
        let mut peak = 0.0_f64;
        let mut mean = 0.0;
        let mut squared_deviations = 0.0;
        let mut change = 0.0;
        let mut previous: Option<f64> = None;
        for (i, &sum) in self.blocks.iter().enumerate() {
            let start = i as u64 * self.width;
            let len = (report.frames - start).min(self.width);
            let power = sum / len as f64;
            let level = power.sqrt();
            peak = peak.max(level);
            // Duration-weighted Welford update keeps a steady level at zero variance.
            let delta = level - mean;
            mean += delta * (len as f64 / (start + len) as f64);
            squared_deviations += len as f64 * delta * (level - mean);
            if let Some(last) = previous {
                change += (level - last).abs();
            }
            previous = Some(level);

            // Split boundary blocks proportionally, including a short final block.
            let left = start as f64 / frames * SECTIONS as f64;
            let right = (start + len) as f64 / frames * SECTIONS as f64;
            for (section, value) in contour
                .iter_mut()
                .enumerate()
                .take(right.ceil() as usize)
                .skip(left.floor() as usize)
            {
                let overlap = right.min((section + 1) as f64) - left.max(section as f64);
                *value += overlap * power;
            }
        }
        let max_power = contour.iter().copied().fold(0.0, f64::max);
        let level_contour = contour.map(|power| (power / max_power).sqrt());
        let contrast = 1.0 - level_contour.iter().copied().fold(1.0, f64::min);
        let variance = (squared_deviations / frames).max(0.0);
        let dynamics = (2.0 * variance.sqrt() / peak).min(1.0);
        let variation = change / (peak * self.blocks.len().saturating_sub(1).max(1) as f64);

        let duration = report.duration_seconds();
        let spectrum = &report.spectrum;
        let brightness = (spectrum.centroid_hz.unwrap_or(0.0) / 500.0).ln_1p() / 17.0_f64.ln();
        let brightness = brightness.min(1.0);
        let bass = (spectrum.band_power[0] + spectrum.band_power[1]).min(1.0);
        // A single sustained note has one attack but no repeated activity.
        let activity = (attacks.saturating_sub(1) as f64 / (8.0 * duration)).min(1.0);
        let pulse = report.rhythm.bpm.map_or(0.0, |bpm| {
            let coverage = report.rhythm.beat_frames.len() as f64 * 60.0 / (bpm * duration);
            report.rhythm.confidence * coverage.min(1.0)
        });
        let speed = report.rhythm.bpm.unwrap_or(0.0) / 240.0;
        let sustain = report.rms / f64::from(report.peak);
        let energy = 0.35 * sustain + 0.35 * activity + 0.2 * speed + 0.1 * brightness;
        Metrics {
            energy: energy.min(1.0),
            brightness,
            bass,
            density: 0.5 * (entropy(&spectrum.band_power) + activity),
            rhythm: pulse,
            dynamics,
            complexity: (0.6 * entropy(&report.tonality.chroma) + 0.4 * variation).min(1.0),
            contrast,
            level_contour,
        }
    }
}

fn entropy(distribution: &[f64]) -> f64 {
    let sum: f64 = distribution
        .iter()
        .filter(|&&p| p > 0.0)
        .map(|p| -p * p.ln())
        .sum();
    (sum / (distribution.len() as f64).ln()).clamp(0.0, 1.0)
}
