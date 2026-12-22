//! Fold spectral peaks into a track-level pitch-class distribution.

use std::fmt;

/// Chroma bin names, in ascending semitones from C. Accidentals use sharps.
pub const PITCH_CLASSES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The two modes considered by the global key estimator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Major key.
    Major,
    /// Minor key.
    Minor,
}

/// A tonic pitch class and its mode, displayed as e.g. `F# minor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// Name of the tonic, drawn from [PITCH_CLASSES].
    pub tonic: &'static str,
    /// Major or minor.
    pub mode: Mode,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mode = match self.mode {
            Mode::Major => "major",
            Mode::Minor => "minor",
        };
        write!(f, "{} {mode}", self.tonic)
    }
}

/// Summary of the pitched content across all channels and windows.
#[derive(Debug, Default, PartialEq)]
pub struct Tonality {
    /// Relative peak strengths in [PITCH_CLASSES] order. Sums to one when
    /// pitch evidence is present, otherwise all bins are zero.
    pub chroma: [f64; 12],
    /// Best-supported global key, if the evidence distinguishes one.
    pub key: Option<Key>,
    /// Profile fit and separation from the runner-up, from 0 to 1.
    /// Zero when no key is reported.
    pub confidence: f64,
}

#[derive(Default)]
pub(crate) struct ChromaAccumulator {
    weights: [f64; 12],
    peak_power: f64,
}

impl ChromaAccumulator {
    pub(crate) fn add_window(&mut self, power: &[f64], bin_hz: f64) {
        let total: f64 = power.iter().sum();
        if total == 0.0 {
            return;
        }
        // Ignore diffuse energy and sidelobes of dominant tones, especially
        // where the input starts or ends partway through a window.
        let strongest = power.iter().copied().fold(0.0, f64::max);
        let threshold = (total * 0.01).max(strongest * 0.04);
        let mut folded = [0.0; 12];
        for (i, triple) in power.windows(3).enumerate() {
            let [left, center, right] = [triple[0], triple[1], triple[2]];
            if center < threshold || center <= left || center < right {
                continue;
            }
            let [l, c, r] = [left, center, right].map(f64::sqrt);
            // For a sine window, the relative heights of the two side bins
            // give this fractional-bin correction for an isolated sinusoid.
            let offset = 1.5 * (r - l) / (l + 2.0 * c + r);
            let hz = (i as f64 + 1.0 + offset) * bin_hz;
            // Include the full half-semitone on either side of A1 and A7.
            let midi = (69.0 + 12.0 * (hz / 440.0).log2()).round();
            if !(33.0..=105.0).contains(&midi) {
                continue;
            }
            let pitch = midi as usize % 12;
            self.peak_power += center;
            folded[pitch] += left + center + right;
        }
        // Compress once per class. Neighboring peaks or octave doublings
        // should not each get a separate vote at full strength.
        for (weight, energy) in self.weights.iter_mut().zip(folded) {
            *weight += energy.sqrt();
        }
    }

    pub(crate) fn finish(self, frames: u64, rate: u32, reference_power: f64) -> Tonality {
        let total: f64 = self.weights.iter().sum();
        // Don't normalize a tiny amount of stop-band leakage to full scale.
        if total == 0.0 || self.peak_power < 0.001 * reference_power {
            return Tonality::default();
        }
        let chroma = self.weights.map(|x| x / total);
        let mut result = Tonality {
            chroma,
            ..Tonality::default()
        };
        // Keep chroma for short clips, but require at least 200 ms for a key.
        if frames < u64::from(rate).div_ceil(5) {
            return result;
        }
        if let Some((key, confidence)) = estimate_key(&chroma) {
            result.key = Some(key);
            result.confidence = confidence;
        }
        result
    }
}

// Krumhansl–Kessler key profiles, indexed by distance from the tonic.
// Data and correlation method: https://rnhart.net/articles/key-finding/
const MAJOR: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

fn centered(values: &[f64; 12]) -> ([f64; 12], f64) {
    let mean = values.iter().sum::<f64>() / 12.0;
    let deviations = values.map(|v| v - mean);
    let norm = deviations.iter().map(|v| v * v).sum::<f64>().sqrt();
    (deviations, norm)
}

fn estimate_key(chroma: &[f64; 12]) -> Option<(Key, f64)> {
    // Reject isolated notes, dyads and near-uniform distributions before
    // correlation, which would otherwise amplify tiny deviations.
    let (values, norm) = centered(chroma);
    let strongest = chroma.iter().copied().fold(0.0, f64::max);
    let minimum = (strongest * 0.15).max(0.05);
    if norm < 0.08 || chroma.iter().filter(|&&x| x >= minimum).count() < 3 {
        return None;
    }

    let mut winner = None;
    let mut best = -1.0;
    let mut second = -1.0;
    for (mode, profile) in [(Mode::Major, MAJOR), (Mode::Minor, MINOR)] {
        let (template, length) = centered(&profile);
        for (root, tonic) in PITCH_CLASSES.iter().enumerate() {
            let correlation = template
                .iter()
                .enumerate()
                .map(|(i, weight)| weight * values[(root + i) % 12])
                .sum::<f64>()
                / (norm * length);
            if correlation > best {
                second = best;
                best = correlation;
                winner = Some(Key { tonic, mode });
            } else if correlation > second {
                second = correlation;
            }
        }
    }
    let margin = best - second;
    if best < 0.55 || margin < 0.025 {
        return None;
    }
    // Discount close calls until the top two fits differ by 0.2.
    let confidence = best * (margin / 0.2).min(1.0);
    Some((winner?, confidence.clamp(0.0, 1.0)))
}
