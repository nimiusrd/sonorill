//! Acoustic descriptors that reuse transforms already needed by the analyzer.

use crate::cepstrum::Cepstrum;
use crate::contour::PitchHistory;
use crate::{FFT_SIZE, Mfcc, MfccCorrelations, PitchContour};

pub(crate) const BANDS: usize = 24;
pub(crate) const BINS: usize = 12;
const STRIDE: usize = 3;
const LAGS: usize = BINS * STRIDE;

/// Acoustic detail beyond the average spectrum and detected beats.
/// Missing measurements do not contribute to the corresponding comparisons.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Texture {
    /// Mean absolute change of relative band amplitudes per half-FFT hop,
    /// weighted by the fourth root of window power. The first band is below
    /// 62.5 Hz, then third-octaves, with an open upper band. Each value is
    /// in 0..=1. None without two non-silent windows.
    pub spectral_change: Option<[f64; BANDS]>,
    /// RMS change in each band's relative amplitude, divided by its
    /// mean amplitude plus 0.0025. Unlike [Self::spectral_change], this
    /// emphasizes intermittent attacks even away from the loudest bands.
    /// Values lie in 0..=400. None without two non-silent windows.
    pub spectral_modulation: Option<[f64; BANDS]>,
    /// Mean absolute difference from the next lower band within each
    /// non-silent window, using the same relative amplitudes and weighting.
    /// The first band is compared to zero. None on silence.
    pub spectral_edges: Option<[f64; BANDS]>,
    /// Mel-frequency cepstral statistics for comparing spectral envelopes.
    /// Requires two windows with in-band energy, a rate of at least 22,050 Hz
    /// and sufficient frequency resolution for all 64 filters.
    pub mfcc: Option<Mfcc>,
    /// Motion shared by nearby cepstral coefficients. Derived from the
    /// same windows as [Self::mfcc], unavailable from means and spreads alone.
    pub mfcc_correlations: Option<MfccCorrelations>,
    /// Changes in pitch-class balance across the recording. None with
    /// fewer than 16 pitch windows or negligible variation.
    pub pitch_contour: Option<PitchContour>,
    /// Centered autocorrelation of onset strength in −1..=1. Groups of
    /// three lags (about 10–30, 40–60, …, 340–360 ms). None without about
    /// one second of measurements, a suitable time base or enough variation.
    pub onset_correlation: Option<[f64; BINS]>,
}

pub(crate) struct SpectralChange {
    pub(crate) pitch: PitchHistory,
    cepstrum: Option<Cepstrum>,
    ends: [usize; BANDS],
    previous: Option<[f64; BANDS]>,
    change: [f64; BANDS],
    squared_change: [f64; BANDS],
    amplitude: [f64; BANDS],
    weight: f64,
    edges: [f64; BANDS],
    edge_weight: f64,
}

impl SpectralChange {
    pub(crate) fn new(rate: u32) -> Self {
        // Precompute exclusive FFT bin boundaries, including Nyquist once.
        let bins = FFT_SIZE / 2 + 1;
        let ends = std::array::from_fn(|i| {
            if i == BANDS - 1 {
                return bins;
            }
            let hz = 62.5 * (i as f64 / 3.0).exp2();
            ((hz * FFT_SIZE as f64 / f64::from(rate)).ceil() as usize).min(bins)
        });
        Self {
            cepstrum: Cepstrum::new(rate),
            pitch: PitchHistory::default(),
            ends,
            previous: None,
            change: [0.0; BANDS],
            squared_change: [0.0; BANDS],
            amplitude: [0.0; BANDS],
            weight: 0.0,
            edges: [0.0; BANDS],
            edge_weight: 0.0,
        }
    }

    pub(crate) fn push(&mut self, power: &[f64]) {
        let mut start = 0;
        let mut total = 0.0;
        let amplitudes = self.ends.map(|end| {
            let energy = power[start..end].iter().sum::<f64>();
            start = end;
            total += energy;
            energy.sqrt()
        });
        if total == 0.0 {
            return;
        }
        let sum = amplitudes.iter().sum::<f64>();
        let current = amplitudes.map(|a| a / sum);
        let weight = total.sqrt().sqrt();
        if let Some(cepstrum) = &mut self.cepstrum {
            cepstrum.push(power, weight);
        }
        // Measure contrast before averaging. Peaks that trade places in
        // neighboring bands would disappear in the mean spectrum.
        let mut lower = 0.0;
        for (i, &amplitude) in current.iter().enumerate() {
            self.edges[i] += weight * (amplitude - lower).abs();
            self.amplitude[i] += weight * amplitude;
            lower = amplitude;
        }
        self.edge_weight += weight;
        if let Some(last) = self.previous.replace(current) {
            for i in 0..BANDS {
                let delta = (current[i] - last[i]).abs();
                self.change[i] += weight * delta;
                self.squared_change[i] += weight * delta * delta;
            }
            self.weight += weight;
        }
    }

    pub(crate) fn edges(&self) -> Option<[f64; BANDS]> {
        (self.edge_weight > 0.0).then(|| self.edges.map(|x| x / self.edge_weight))
    }

    pub(crate) fn finish(&self) -> Option<[f64; BANDS]> {
        (self.weight > 0.0).then(|| self.change.map(|x| x / self.weight))
    }

    fn modulation(&self) -> Option<[f64; BANDS]> {
        // Count all windows for the mean, only transitions for the RMS.
        // A floor of 0.25% of the total amplitude limits the contribution
        // of very quiet bands. Both measurements are gain independent.
        (self.weight > 0.0).then(|| {
            std::array::from_fn(|i| {
                let rms = (self.squared_change[i] / self.weight).sqrt();
                let mean = self.amplitude[i] / self.edge_weight;
                rms / (mean + 0.0025)
            })
        })
    }

    pub(crate) fn write_to(self, texture: &mut Texture) {
        texture.spectral_edges = self.edges();
        texture.spectral_change = self.finish();
        texture.spectral_modulation = self.modulation();
        texture.pitch_contour = self.pitch.finish();
        texture.mfcc_correlations = self.cepstrum.as_ref().and_then(Cepstrum::correlations);
        texture.mfcc = self.cepstrum.and_then(Cepstrum::finish);
    }
}

pub(crate) struct OnsetCorrelation {
    count: u64,
    sum: f64,
    squares: f64,
    first: [f64; LAGS],
    recent: [f64; LAGS],
    products: [f64; LAGS],
}

impl OnsetCorrelation {
    pub(crate) fn new() -> Self {
        Self {
            count: 0,
            sum: 0.0,
            squares: 0.0,
            first: [0.0; LAGS],
            recent: [0.0; LAGS],
            products: [0.0; LAGS],
        }
    }

    pub(crate) fn push(&mut self, strength: f64) {
        if self.count < LAGS as u64 {
            self.first[self.count as usize] = strength;
        }
        self.count += 1;
        self.sum += strength;
        self.squares += strength * strength;
        for (dot, &previous) in self.products.iter_mut().zip(&self.recent) {
            *dot += strength * previous;
        }
        self.recent.rotate_right(1);
        self.recent[0] = strength;
    }

    pub(crate) fn finish(self, hop_seconds: f64) -> Option<[f64; BINS]> {
        if self.count < 100 || (hop_seconds - 0.01).abs() > 0.0005 {
            return None;
        }
        let n = self.count as f64;
        let mean = self.sum / n;
        let variance = self.squares - self.sum * mean;
        if variance <= 1e-10 * self.squares {
            return None;
        }
        // At lag k the two overlapping slices omit the first and last k
        // values respectively. Center their dot product with the global
        // mean without retaining the full sequence.
        let mut omitted = 0.0;
        let mut bins = [0.0; BINS];
        for (i, dot) in self.products.into_iter().enumerate() {
            omitted += self.first[i] + self.recent[i];
            let lag = (i + 1) as f64;
            let centered = dot - mean * (2.0 * self.sum - omitted) + (n - lag) * mean * mean;
            bins[i / STRIDE] += (centered / variance).clamp(-1.0, 1.0) / STRIDE as f64;
        }
        Some(bins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intermittent_attacks_and_even_changes_can_have_the_same_mean() {
        let mut silence = SpectralChange::new(4096);
        let mut bins = [0.0; FFT_SIZE / 2 + 1];
        silence.push(&bins);
        assert_eq!(silence.modulation(), None);
        bins[62] = 1.0;
        silence.push(&bins);
        assert_eq!(silence.modulation(), None);
        silence.push(&bins);
        assert_eq!(silence.modulation(), Some([0.0; BANDS]));

        let measure = |levels: [f64; 5], gain: f64| {
            let mut signal = SpectralChange::new(4096);
            let mut bins = [0.0; FFT_SIZE / 2 + 1];
            for share in levels {
                // Constant power in two bands. Equal power also gives
                // equal relative amplitudes at the midpoint.
                bins[62] = gain * share;
                bins[63] = gain * (1.0 - share);
                signal.push(&bins);
            }
            (signal.finish().unwrap(), signal.modulation().unwrap())
        };
        let bursts = [0.0, 1.0, 1.0, 0.0, 0.0];
        let (mean, sharp) = measure(bursts, 1.0);
        let (even_mean, even) = measure([0.0, 0.5, 1.0, 0.5, 0.0], 1.0);
        assert_eq!(mean, even_mean);
        assert!((sharp[0] - 0.5_f64.sqrt() / 0.4025).abs() < 1e-12);
        assert!((even[0] - 0.5 / 0.4025).abs() < 1e-12);
        assert!(sharp[0] > even[0]);
        assert!(sharp[2..].iter().all(|&v| v == 0.0));
        assert_eq!(measure(bursts, 16.0), (mean, sharp));
    }

    #[test]
    fn adjacent_band_contrast_is_measured_before_time_averaging() {
        let mut bins = [0.0; FFT_SIZE / 2 + 1];
        let mut alternating = SpectralChange::new(4096);
        alternating.push(&bins);
        assert_eq!(alternating.edges(), None);
        bins[62] = 1.0;
        alternating.push(&bins);
        assert_eq!(alternating.edges().unwrap()[..3], [1.0, 1.0, 0.0]);
        bins[62] = 0.0;
        bins[63] = 1.0;
        alternating.push(&bins);
        assert_eq!(alternating.edges().unwrap()[..3], [0.5, 1.0, 0.5]);

        // Identical average amplitudes, but the two peaks now coincide.
        bins[62] = 1.0;
        let mut steady = SpectralChange::new(4096);
        steady.push(&bins);
        assert_eq!(steady.edges().unwrap()[..3], [0.5, 0.0, 0.5]);
        assert_eq!(steady.finish(), None);
    }

    #[test]
    fn changes_use_real_band_edges_and_ignore_gain_and_empty_windows() {
        let mut signal = SpectralChange::new(4096);
        let mut bins = [0.0; FFT_SIZE / 2 + 1];
        bins[62] = 1.0;
        signal.push(&bins);
        bins[62] = 0.0;
        signal.push(&bins);
        bins[63] = 16.0;
        signal.push(&bins);
        bins[63] = 1.0;
        signal.push(&bins);
        // The three non-silent windows have weights 1, 2 and 1.
        assert_eq!(signal.edges().unwrap()[..3], [0.25, 1.0, 0.75]);
        let change = signal.finish().unwrap();
        assert_eq!(change[..2], [2.0 / 3.0; 2]);
        assert_eq!(change[2..], [0.0; BANDS - 2]);
    }

    #[test]
    fn one_window_is_insufficient_and_nyquist_is_counted() {
        let mut bins = [0.0; FFT_SIZE / 2 + 1];
        bins[0] = 1.0;
        let mut first = SpectralChange::new(48_000);
        first.push(&bins);
        assert_eq!(first.finish(), None);

        let mut both = SpectralChange::new(48_000);
        both.push(&bins);
        bins.reverse();
        both.push(&bins);
        let measures = both.finish().unwrap();
        assert_eq!(measures[0], 1.0);
        assert_eq!(measures[BANDS - 1], 1.0);
        assert_eq!(measures.iter().sum::<f64>(), 2.0);
    }

    #[test]
    fn streaming_correlation_agrees_with_centering_every_value_offline() {
        // Nonzero mean and different endpoints catch off-by-one errors in the
        // prefix and suffix sums. The stream spans several history lengths.
        let mut tracker = OnsetCorrelation::new();
        let mut series: Vec<_> = (0..173)
            .map(|i| 0.35 + f64::from((i * 19) % 17) / 23.0)
            .collect();
        for &value in &series {
            tracker.push(value);
        }
        let actual = tracker.finish(0.01).unwrap();
        let mean = series.iter().sum::<f64>() / series.len() as f64;
        for x in &mut series {
            *x -= mean;
        }
        let norm = series.iter().map(|x| x * x).sum::<f64>();
        let mut expected = [0.0; BINS];
        for lag in 1..=LAGS {
            let dot: f64 = series.iter().zip(&series[lag..]).map(|(x, y)| x * y).sum();
            expected[(lag - 1) / STRIDE] += dot / norm / STRIDE as f64;
        }
        for (x, y) in actual.into_iter().zip(expected) {
            assert!((x - y).abs() < 1e-12, "{x} vs {y}");
        }
    }

    #[test]
    fn correlation_requires_a_suitable_clock_length_and_variance() {
        for (n, hop, step) in [(99, 0.01, 1.0), (200, 0.03, 1.0), (240, 0.01, 0.0)] {
            let mut tracker = OnsetCorrelation::new();
            for i in 0..n {
                tracker.push(0.7 + step * f64::from(i % 3));
            }
            assert!(tracker.finish(hop).is_none());
        }
    }
}
