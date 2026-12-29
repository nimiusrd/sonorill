//! Mel-frequency cepstral coefficients computed from the existing power spectrum.

use crate::FFT_SIZE;
use std::f64::consts::PI;
use std::sync::OnceLock;

const FILTERS: usize = 64;
const CUTOFF: u32 = 11_025;
/// Number of non-constant coefficients retained in [Mfcc].
pub const MFCC_COUNT: usize = 19;
const NEIGHBORS: usize = 3;
const PAIRS: usize = NEIGHBORS * MFCC_COUNT - NEIGHBORS * (NEIGHBORS + 1) / 2;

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

    // With enough context to compare motion separately, give the center
    // and spread equal weight. Bound the influence of an outlying order
    // (e.g. a large change in the overall spectral slope between mixes).
    pub(crate) fn envelope_similarity(&self, other: &Self) -> f64 {
        let mut distance = 0.0;
        for i in 0..MFCC_COUNT {
            let delta = f64::from(self.mean[i]) - f64::from(other.mean[i]);
            let a = f64::from(self.std_dev[i]);
            let b = f64::from(other.std_dev[i]);
            let error = delta * delta + (a - b).powi(2);
            let scale = a * a + b * b + 512.0 / (i + 1) as f64;
            distance += error / (scale + 0.5 * error);
        }
        (1.0 + 4.0 * distance / MFCC_COUNT as f64).recip()
    }
}

/// How adjacent cepstral coefficients vary together across windows.
/// The 51 correlations use the same window weights as [Mfcc]. Each
/// variance includes one extra unit to suppress nearly constant orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MfccCorrelations([i8; PAIRS]);

impl MfccCorrelations {
    /// Restore the 51 quantized correlations returned by [Self::values].
    /// Returns `None` for a different length or a value outside −127..=127.
    /// Use the [Mfcc] statistics from the same analysis.
    pub fn from_values(values: &[i8]) -> Option<Self> {
        let values: [i8; PAIRS] = values.try_into().ok()?;
        (!values.contains(&i8::MIN)).then_some(Self(values))
    }

    /// Signed correlations scaled by 127. For each order 2 through 19,
    /// list up to three preceding orders, lowest first.
    pub fn values(&self) -> &[i8] {
        &self.0
    }

    /// Symmetric agreement in 0..=1. Identical correlations score one.
    pub fn similarity(&self, other: &Self) -> f64 {
        let distance: i32 = self
            .0
            .iter()
            .zip(&other.0)
            .map(|(&a, &b)| (i32::from(a) - i32::from(b)).pow(2))
            .sum();
        (1.0 + f64::from(distance) / (16.0 * 127.0 * 127.0)).recip()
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
    cross: [f64; PAIRS],
}

impl Cepstrum {
    pub(crate) fn new(rate: u32) -> Option<Self> {
        Some(Self {
            bands: filters(rate)?,
            weight: 0.0,
            multiple: false,
            mean: [0.0; MFCC_COUNT],
            m2: [0.0; MFCC_COUNT],
            cross: [0.0; PAIRS],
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
        let mut deltas = [0.0; MFCC_COUNT];
        let mut pair = 0;
        for (i, row) in basis().iter().enumerate() {
            let value = row.iter().zip(&energy).map(|(a, b)| a * b).sum::<f64>();
            let delta = value - self.mean[i];
            deltas[i] = delta;
            self.mean[i] += fraction * delta;
            self.m2[i] += weight * delta * (value - self.mean[i]);
            // Weighted covariance uses the earlier coefficient's old
            // mean and this coefficient's updated mean.
            for &previous in &deltas[i.saturating_sub(NEIGHBORS)..i] {
                self.cross[pair] += weight * previous * (value - self.mean[i]);
                pair += 1;
            }
        }
    }

    pub(crate) fn correlations(&self) -> Option<MfccCorrelations> {
        if !self.multiple {
            return None;
        }
        // The common weight cancels in the correlation. Adding it to
        // each unnormalized variance keeps the result invariant to gain.
        let scale = self.m2.map(|v| (v.max(0.0) + self.weight).sqrt());
        let mut values = [0; PAIRS];
        let mut pair = 0;
        for (i, &current) in scale.iter().enumerate() {
            for &previous in &scale[i.saturating_sub(NEIGHBORS)..i] {
                let r = self.cross[pair] / (previous * current);
                values[pair] = (127.0 * r.clamp(-1.0, 1.0)).round() as i8;
                pair += 1;
            }
        }
        Some(MfccCorrelations(values))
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
    fn streaming_correlations_match_centering_all_windows_after_the_fact() {
        let mut state = Cepstrum::new(44_100).unwrap();
        let windows = [(12, 1.0), (130, 3.0), (28, 2.0), (200, 1.5)].map(|(bin, weight)| {
            let mut power = [0.0; FFT_SIZE / 2 + 1];
            power[bin] = 1.0;
            let mut single = Cepstrum::new(44_100).unwrap();
            single.push(&power, weight);
            state.push(&power, weight);
            (single.mean, weight)
        });
        let total: f64 = windows.iter().map(|(_, w)| w).sum();
        let average = |i: usize| windows.iter().map(|(v, w)| v[i] * w).sum::<f64>() / total;
        let covariance = |i: usize, j: usize| {
            let (a, b) = (average(i), average(j));
            windows
                .iter()
                .map(|(v, w)| w * (v[i] - a) * (v[j] - b))
                .sum::<f64>()
                / total
        };
        let actual = state.correlations().unwrap();
        let mut packed = actual.values().iter();
        for i in 1..MFCC_COUNT {
            for j in 0..i {
                if i - j <= 3 {
                    let scale = ((covariance(i, i) + 1.0) * (covariance(j, j) + 1.0)).sqrt();
                    let expected = 127.0 * covariance(i, j) / scale;
                    assert!((expected - f64::from(*packed.next().unwrap())).abs() <= 0.5);
                }
            }
        }
        assert_eq!(packed.next(), None);
        assert_eq!(actual.values().len(), 51);
        assert_eq!(actual.similarity(&actual), 1.0);
    }

    #[test]
    fn one_outlying_order_cannot_dominate_the_long_envelope() {
        let zero = [0.0; MFCC_COUNT];
        let a = Mfcc::from_stats(zero, zero).unwrap();
        let mut outlier = zero;
        outlier[0] = f32::MAX;
        let b = Mfcc::from_stats(outlier, outlier).unwrap();
        let c = Mfcc::from_stats([f32::MIN; MFCC_COUNT], zero).unwrap();
        assert_eq!(b.envelope_similarity(&b), 1.0);
        assert_eq!(a.envelope_similarity(&b), b.envelope_similarity(&a));
        assert!(a.envelope_similarity(&b) > 0.7);
        assert!(a.envelope_similarity(&c) < 0.2);
        assert!(a.envelope_similarity(&c).is_finite());
    }

    #[test]
    fn flat_power_has_zero_non_constant_coefficients_at_common_rates() {
        for rate in [22_050, 32_000, 44_100, 48_000, 96_000, 192_000] {
            let mut state = Cepstrum::new(rate).unwrap();
            let power = [1.0; FFT_SIZE / 2 + 1];
            state.push(&power, 1.0);
            state.push(&[16.0; FFT_SIZE / 2 + 1], 2.0);
            assert!(
                state
                    .correlations()
                    .unwrap()
                    .values()
                    .iter()
                    .all(|&x| x == 0)
            );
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
        assert!(state.correlations().is_none());
        assert!(state.finish().is_none());
    }
}
