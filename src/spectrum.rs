use std::f64::consts::{PI, TAU};

/// Number of frames per transform. Bin spacing is sample_rate / FFT_SIZE Hz.
pub const FFT_SIZE: usize = 4096;
const HOP: usize = FFT_SIZE / 2;

/// Lower inclusive band edges in Hz. The final band includes the Nyquist bin.
pub const BAND_EDGES_HZ: [u32; 7] = [0, 60, 250, 500, 2_000, 4_000, 6_000];

/// A one-sided power spectrum summarized over the stream.
#[derive(Debug, PartialEq)]
pub struct Spectrum {
    /// Center frequency of the strongest FFT bin, including DC. None for zero power.
    pub dominant_hz: Option<f64>,
    /// Power-weighted mean frequency. None for zero power.
    pub centroid_hz: Option<f64>,
    /// Fraction of power in each band, ordered by [BAND_EDGES_HZ].
    /// A silent stream has seven zeros.
    pub band_power: [f64; BAND_EDGES_HZ.len()],
}

#[derive(Default, Clone, Copy)]
struct Complex {
    re: f64,
    im: f64,
}

struct Fft {
    roots: Vec<Complex>,
    values: Vec<Complex>,
}

impl Fft {
    fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 2);
        let roots = (0..n / 2)
            .map(|k| {
                let (im, re) = (-TAU * k as f64 / n as f64).sin_cos();
                Complex { re, im }
            })
            .collect();
        Self {
            roots,
            values: vec![Complex::default(); n],
        }
    }

    // Forward radix-2 Cooley–Tukey transform. Load in bit-reversed order
    // so that the final bins are in ascending frequency order.
    fn transform(&mut self, input: impl Iterator<Item = f64>) -> &[Complex] {
        let n = self.values.len();
        let shift = usize::BITS - n.ilog2();
        for (i, re) in input.enumerate() {
            self.values[i.reverse_bits() >> shift] = Complex { re, im: 0.0 };
        }
        let mut size = 2;
        while size <= n {
            for block in self.values.chunks_exact_mut(size) {
                let (left, right) = block.split_at_mut(size / 2);
                for (k, (a, b)) in left.iter_mut().zip(right).enumerate() {
                    let w = self.roots[k * (n / size)];
                    let re = w.re * b.re - w.im * b.im;
                    let im = w.re * b.im + w.im * b.re;
                    *b = Complex {
                        re: a.re - re,
                        im: a.im - im,
                    };
                    a.re += re;
                    a.im += im;
                }
            }
            size *= 2;
        }
        &self.values
    }
}

pub(crate) struct SpectralAnalyzer {
    channels: usize,
    input: Vec<f32>,
    filled: usize,
    window: Vec<f64>,
    fft: Fft,
    power: Vec<f64>,
}

impl SpectralAnalyzer {
    pub(crate) fn new(channels: usize) -> Self {
        Self {
            channels,
            input: vec![0.0; FFT_SIZE * channels],
            filled: HOP, // left zero padding for the first half-window
            // Adjacent squared sine windows sum to one, even at hop boundaries.
            window: (0..FFT_SIZE)
                .map(|i| (PI * (i as f64 + 0.5) / FFT_SIZE as f64).sin())
                .collect(),
            fft: Fft::new(FFT_SIZE),
            power: vec![0.0; FFT_SIZE / 2 + 1],
        }
    }

    pub(crate) fn push(&mut self, frame: &[f32]) {
        let offset = self.filled * self.channels;
        self.input[offset..offset + self.channels].copy_from_slice(frame);
        self.filled += 1;
        if self.filled == FFT_SIZE {
            self.analyze_window();
        }
    }

    fn analyze_window(&mut self) {
        // Combine powers, so opposite-polarity stereo cannot cancel out.
        for ch in 0..self.channels {
            let input = self
                .input
                .chunks_exact(self.channels)
                .zip(&self.window)
                .map(|(frame, w)| f64::from(frame[ch]) * w);
            let bins = self.fft.transform(input);
            for (k, (power, bin)) in self.power.iter_mut().zip(bins).enumerate() {
                // DC and Nyquist have no negative-frequency partner.
                let weight = if k == 0 || k == FFT_SIZE / 2 {
                    1.0
                } else {
                    2.0
                };
                *power += weight * (bin.re * bin.re + bin.im * bin.im);
            }
        }
        self.input.copy_within(HOP * self.channels.., 0);
        self.filled = self.filled.saturating_sub(HOP);
    }

    pub(crate) fn finish(mut self, rate: u32) -> Spectrum {
        while self.filled > 0 {
            self.input[self.filled * self.channels..].fill(0.0);
            self.analyze_window();
        }
        let mut result = Spectrum {
            dominant_hz: None,
            centroid_hz: None,
            band_power: [0.0; BAND_EDGES_HZ.len()],
        };
        let total: f64 = self.power.iter().sum();
        if total == 0.0 {
            return result;
        }
        let mut max = 0.0;
        let mut centroid = 0.0;
        for (k, power) in self.power.into_iter().enumerate() {
            let hz = k as f64 * f64::from(rate) / FFT_SIZE as f64;
            let band = BAND_EDGES_HZ.partition_point(|&edge| f64::from(edge) <= hz) - 1;
            result.band_power[band] += power / total;
            centroid += hz * (power / total);
            if power > max {
                max = power;
                result.dominant_hz = Some(hz);
            }
        }
        result.centroid_hz = Some(centroid);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_matches_direct_dft_including_phase() {
        for n in [2, 4, 8, 32, 128] {
            let mut fft = Fft::new(n);
            let input = (0..n)
                .map(|i| ((i * 17 + 3) % 23) as f64 / 11.0 - 1.0)
                .collect::<Vec<_>>();
            for (k, bin) in fft.transform(input.iter().copied()).iter().enumerate() {
                let mut expected = Complex::default();
                for (j, x) in input.iter().enumerate() {
                    let angle = -TAU * (k * j) as f64 / n as f64;
                    expected.re += x * angle.cos();
                    expected.im += x * angle.sin();
                }
                assert!((bin.re - expected.re).abs() < 1e-10, "real n={n} k={k}");
                assert!((bin.im - expected.im).abs() < 1e-10, "imag n={n} k={k}");
            }
        }
    }
}
