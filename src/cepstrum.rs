//! Mel-frequency cepstral coefficients computed from the existing power spectrum.

use crate::FFT_SIZE;
use std::f64::consts::PI;
use std::sync::OnceLock;

const FILTERS: usize = 64;
const CUTOFF: u32 = 11_025;
/// Number of non-constant coefficients retained in [Mfcc].
pub const MFCC_COUNT: usize = 19;

/// Means and population standard deviations of MFCCs 1 through 19.
/// The constant coefficient (overall level) is omitted. Compare statistics
/// computed with the same filter bank, log scale and transform conventions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mfcc {
    mean: [f32; MFCC_COUNT],
    std_dev: [f32; MFCC_COUNT],
}

impl Mfcc {
    /// Import summaries in increasing coefficient order, rejecting non-finite
    /// numbers and negative standard deviations.
    pub fn from_stats(mean: [f32; MFCC_COUNT], std_dev: [f32; MFCC_COUNT]) -> Option<Self> {
        (mean.iter().all(|x| x.is_finite()) && std_dev.iter().all(|x| x.is_finite() && *x >= 0.0))
            .then_some(Self { mean, std_dev })
    }

    /// Time averages of the coefficients, weighted by the fourth root of window power.
    pub fn mean(&self) -> &[f32; MFCC_COUNT] {
        &self.mean
    }

    /// Population standard deviations, using the same weights as [Self::mean].
    pub fn std_dev(&self) -> &[f32; MFCC_COUNT] {
        &self.std_dev
    }

    /// Symmetric timbre similarity in 0..=1. Identical summaries score one.
    pub fn similarity(&self, other: &Self) -> f64 {
        let mut distance = 0.0;
        for i in 0..MFCC_COUNT {
            let delta = f64::from(self.mean[i]) - f64::from(other.mean[i]);
            let a = f64::from(self.std_dev[i]);
            let b = f64::from(other.std_dev[i]);
            // Compare the center and a two-standard-deviation spread.
            // Regularize by coefficient order. Low orders often vary much
            // more, while steady sounds can have near-zero variance.
            let floor = 2048.0 / (i + 1) as f64;
            distance += (delta * delta + 4.0 * (a - b).powi(2)) / (a * a + b * b + floor);
        }
        (1.0 + 2.0 * distance / MFCC_COUNT as f64).recip()
    }
}

// Orthonormal type-II DCT. Its basis is independent of the sample rate.
fn basis() -> &'static [[f64; FILTERS]; MFCC_COUNT] {
    static MATRIX: OnceLock<[[f64; FILTERS]; MFCC_COUNT]> = OnceLock::new();
    MATRIX.get_or_init(|| {
        std::array::from_fn(|i| {
            let frequency = PI * (i + 1) as f64 / FILTERS as f64;
            std::array::from_fn(|k| {
                (2.0 / FILTERS as f64).sqrt() * (frequency * (k as f64 + 0.5)).cos()
            })
        })
    })
}

struct Band {
    start: usize,
    weights: Box<[f64]>,
}

fn filters(rate: u32) -> Option<Vec<Band>> {
    if rate < 2 * CUTOFF {
        return None;
    }
    // Linear below 1 kHz, then 27 mel steps per frequency ratio of 6.4.
    let factor = 6.4_f64.ln() / 27.0;
    let top = 15.0 + (f64::from(CUTOFF) / 1000.0).ln() / factor;
    let hz = |i: usize| {
        let step = top * i as f64 / (FILTERS + 1) as f64;
        if step < 15.0 {
            step * 1000.0 / 15.0
        } else {
            1000.0 * ((step - 15.0) * factor).exp()
        }
    };
    let bin_hz = f64::from(rate) / FFT_SIZE as f64;
    let bin = |hz: f64| ((hz / bin_hz).ceil() as usize).min(FFT_SIZE / 2 + 1);
    let mut bands = Vec::with_capacity(FILTERS);
    for i in 0..FILTERS {
        let [left, center, right] = [i, i + 1, i + 2].map(hz);
        let start = bin(left);
        let mut weights: Box<[_]> = (start..bin(right))
            .map(|k| {
                let f = k as f64 * bin_hz;
                ((f - left) / (center - left))
                    .min((right - f) / (right - center))
                    .max(0.0)
            })
            .collect();
        // Sampled area normalization keeps a flat power spectrum flat.
        // Very coarse transforms can leave a whole filter unsupported.
        let area = weights.iter().sum::<f64>();
        if area == 0.0 {
            return None;
        }
        for w in &mut weights {
            *w /= area;
        }
        bands.push(Band { start, weights });
    }
    Some(bands)
}

pub(crate) struct Cepstrum {
    bands: Vec<Band>,
    weight: f64,
    multiple: bool,
    mean: [f64; MFCC_COUNT],
    m2: [f64; MFCC_COUNT],
}

impl Cepstrum {
    pub(crate) fn new(rate: u32) -> Option<Self> {
        Some(Self {
            bands: filters(rate)?,
            weight: 0.0,
            multiple: false,
            mean: [0.0; MFCC_COUNT],
            m2: [0.0; MFCC_COUNT],
        })
    }

    pub(crate) fn push(&mut self, power: &[f64], weight: f64) {
        let mut energy = [0.0; FILTERS];
        for (e, band) in energy.iter_mut().zip(&self.bands) {
            *e = band
                .weights
                .iter()
                .zip(&power[band.start..])
                .map(|(w, x)| w * x)
                .sum();
        }
        let peak = energy.iter().copied().fold(0.0, f64::max);
        if peak == 0.0 {
            return;
        }
        for e in &mut energy {
            *e = 10.0 * (*e / peak).max(1e-8).log10();
        }
        // Weighted Welford update. Silent windows never advance the count.
        self.multiple = self.weight > 0.0;
        self.weight += weight;
        let fraction = weight / self.weight;
        for (i, row) in basis().iter().enumerate() {
            let value = row.iter().zip(&energy).map(|(a, b)| a * b).sum::<f64>();
            let delta = value - self.mean[i];
            self.mean[i] += fraction * delta;
            self.m2[i] += weight * delta * (value - self.mean[i]);
        }
    }

    pub(crate) fn finish(self) -> Option<Mfcc> {
        self.multiple.then(|| Mfcc {
            mean: self.mean.map(|x| x as f32),
            std_dev: self.m2.map(|v| (v.max(0.0) / self.weight).sqrt() as f32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_power_has_zero_non_constant_coefficients_at_common_rates() {
        for rate in [22_050, 32_000, 44_100, 48_000, 96_000, 192_000] {
            let mut state = Cepstrum::new(rate).unwrap();
            let power = [1.0; FFT_SIZE / 2 + 1];
            state.push(&power, 1.0);
            state.push(&[16.0; FFT_SIZE / 2 + 1], 2.0);
            let stats = state.finish().unwrap();
            assert!(
                stats
                    .mean()
                    .iter()
                    .chain(stats.std_dev())
                    .all(|x| x.abs() < 1e-10)
            );
        }
    }

    #[test]
    fn dct_excludes_level_and_has_orthonormal_rows() {
        for (i, row) in basis().iter().enumerate() {
            assert!(row.iter().sum::<f64>().abs() < 1e-12);
            for (j, other) in basis().iter().enumerate() {
                let dot = row.iter().zip(other).map(|(x, y)| x * y).sum::<f64>();
                assert!((dot - f64::from(i == j)).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn weighted_stream_matches_a_mixture_of_two_constant_spectra() {
        let input = |k| {
            let mut power = [0.0; FFT_SIZE / 2 + 1];
            power[k] = 1.0;
            power
        };
        let constant = |k| {
            let mut state = Cepstrum::new(44_100).unwrap();
            state.push(&input(k), 1.0);
            state.push(&input(k), 1.0);
            state.finish().unwrap()
        };
        let a = constant(12);
        let b = constant(130);
        assert!(a.similarity(&b) < 0.8);
        let mut state = Cepstrum::new(44_100).unwrap();
        state.push(&input(12), 1.0);
        state.push(&input(2048), 8.0); // wholly above the last filter
        state.push(&input(130), 3.0);
        let mixed = state.finish().unwrap();
        for i in 0..MFCC_COUNT {
            let (x, y) = (a.mean[i], b.mean[i]);
            assert!((mixed.mean[i] - (x + 3.0 * y) / 4.0).abs() < 1e-5);
            assert!((mixed.std_dev[i] - (x - y).abs() * 3.0_f32.sqrt() / 4.0).abs() < 1e-5);
        }
    }

    #[test]
    fn unsupported_filters_and_single_nonempty_windows_have_no_summary() {
        for rate in [1, 8000, 22_049, u32::MAX] {
            assert!(Cepstrum::new(rate).is_none());
        }
        let mut state = Cepstrum::new(48_000).unwrap();
        state.push(&[1.0; FFT_SIZE / 2 + 1], 1.0);
        state.push(&[0.0; FFT_SIZE / 2 + 1], 0.0);
        assert!(state.finish().is_none());
    }
}
