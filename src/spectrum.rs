use crate::texture::{SpectralChange, Texture};
use crate::tonality::{ChromaAccumulator, Tonality};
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

pub(crate) struct Fft {
    roots: Vec<Complex>,
    values: Vec<Complex>,
}

impl Fft {
    pub(crate) fn new(n: usize) -> Self {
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

    pub(crate) fn add_power(&mut self, input: impl Iterator<Item = f64>, power: &mut [f64]) {
        let nyquist = power.len() - 1;
        for (k, (sum, bin)) in power.iter_mut().zip(self.transform(input)).enumerate() {
            // DC and Nyquist have no negative-frequency partner.
            let weight = if k == 0 || k == nyquist { 1.0 } else { 2.0 };
            *sum += weight * (bin.re * bin.re + bin.im * bin.im);
        }
    }
}

// Give low notes more bins at high input rates. Decimate only the chroma
// path, reusing the full-rate overlap as filter history and the same FFT.
struct PitchWindow {
    stride: usize,
    kernel: Vec<f64>,
    samples: Vec<f64>,
}

impl PitchWindow {
    fn new(rate: u32, channels: usize) -> Option<Self> {
        // A power of two divides HOP exactly. Keep at least 11,025 Hz
        // after decimation so the chroma band has room for a transition.
        let stride = 1usize << (rate / 11_025).clamp(1, 32).ilog2();
        if stride == 1 {
            return None;
        }
        let radius = 6 * stride;
        // Hann-windowed sinc with cutoff at the new Nyquist frequency.
        let kernel = (0..=2 * radius)
            .map(|i| {
                let x = PI * i.abs_diff(radius) as f64 / stride as f64;
                let sinc = if x == 0.0 { 1.0 } else { x.sin() / x };
                sinc * (0.5 + 0.5 * (x / 6.0).cos()) / stride as f64
            })
            .collect();
        let mut samples = Vec::with_capacity(FFT_SIZE * channels);
        samples.resize(HOP * channels, 0.0);
        Some(Self {
            stride,
            kernel,
            samples,
        })
    }

    fn append_hop(&mut self, input: &[f32], channels: usize) {
        // Take the middle half of each overlapping window exactly once.
        // Both sides have enough real or padded frames for the entire FIR.
        let first = HOP / 2 - self.kernel.len() / 2;
        for start in (first..first + HOP).step_by(self.stride) {
            let frames = input[start * channels..].chunks_exact(channels);
            for ch in 0..channels {
                let sample = frames
                    .clone()
                    .zip(&self.kernel)
                    .map(|(frame, weight)| f64::from(frame[ch]) * weight)
                    .sum::<f64>();
                self.samples.push(sample);
            }
        }
    }

    fn analyze(&mut self, fft: &mut Fft, channels: usize, window: &[f64], power: &mut [f64]) {
        let len = self.samples.len();
        self.samples.resize(FFT_SIZE * channels, 0.0);
        power.fill(0.0);
        for ch in 0..channels {
            let input = self
                .samples
                .chunks_exact(channels)
                .zip(window)
                .map(|(frame, w)| frame[ch] * w);
            fft.add_power(input, power);
        }
        self.samples.copy_within(HOP * channels.., 0);
        self.samples.truncate(len.saturating_sub(HOP * channels));
    }
}

pub(crate) struct SpectralAnalyzer {
    channels: usize,
    rate: u32,
    input: Vec<f32>,
    filled: usize,
    window: Vec<f64>,
    fft: Fft,
    power: Vec<f64>,
    window_power: Vec<f64>,
    pitch_window: Option<PitchWindow>,
    chroma: ChromaAccumulator,
    change: SpectralChange,
}

impl SpectralAnalyzer {
    pub(crate) fn new(channels: usize, rate: u32) -> Self {
        Self {
            channels,
            rate,
            input: vec![0.0; FFT_SIZE * channels],
            filled: HOP, // left zero padding for the first half-window
            // Adjacent squared sine windows sum to one, even at hop boundaries.
            window: (0..FFT_SIZE)
                .map(|i| (PI * (i as f64 + 0.5) / FFT_SIZE as f64).sin())
                .collect(),
            fft: Fft::new(FFT_SIZE),
            power: vec![0.0; FFT_SIZE / 2 + 1],
            window_power: vec![0.0; FFT_SIZE / 2 + 1],
            pitch_window: PitchWindow::new(rate, channels),
            chroma: ChromaAccumulator::default(),
            change: SpectralChange::new(rate),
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
        self.window_power.fill(0.0);
        // Combine powers, so opposite-polarity stereo cannot cancel out.
        for ch in 0..self.channels {
            let input = self
                .input
                .chunks_exact(self.channels)
                .zip(&self.window)
                .map(|(frame, w)| f64::from(frame[ch]) * w);
            self.fft.add_power(input, &mut self.window_power);
        }
        for (sum, power) in self.power.iter_mut().zip(&self.window_power) {
            *sum += power;
        }
        self.change.push(&self.window_power);
        if let Some(pitch) = &mut self.pitch_window {
            pitch.append_hop(&self.input, self.channels);
            if pitch.samples.len() == FFT_SIZE * self.channels {
                self.analyze_pitch_window();
            }
        } else {
            self.chroma
                .add_window(&self.window_power, f64::from(self.rate) / FFT_SIZE as f64);
        }
        self.input.copy_within(HOP * self.channels.., 0);
        self.filled = self.filled.saturating_sub(HOP);
    }

    fn analyze_pitch_window(&mut self) {
        if let Some(pitch) = &mut self.pitch_window {
            pitch.analyze(
                &mut self.fft,
                self.channels,
                &self.window,
                &mut self.window_power,
            );
            self.chroma.add_window(
                &self.window_power,
                f64::from(self.rate) / (FFT_SIZE * pitch.stride) as f64,
            );
        }
    }

    pub(crate) fn finish(mut self, frames: u64, texture: &mut Texture) -> (Spectrum, Tonality) {
        while self.filled > 0 {
            self.input[self.filled * self.channels..].fill(0.0);
            self.analyze_window();
        }
        while self
            .pitch_window
            .as_ref()
            .is_some_and(|p| !p.samples.is_empty())
        {
            self.analyze_pitch_window();
        }
        texture.spectral_change = self.change.finish();
        let mut result = Spectrum {
            dominant_hz: None,
            centroid_hz: None,
            band_power: [0.0; BAND_EDGES_HZ.len()],
        };
        let total: f64 = self.power.iter().sum();
        // The decimated FFT covers the same duration with fewer samples.
        let stride = self.pitch_window.as_ref().map_or(1, |p| p.stride);
        let tonality = self.chroma.finish(frames, self.rate, total / stride as f64);
        if total == 0.0 {
            return (result, tonality);
        }
        let mut max = 0.0;
        let mut centroid = 0.0;
        for (k, power) in self.power.into_iter().enumerate() {
            let hz = k as f64 * f64::from(self.rate) / FFT_SIZE as f64;
            let band = BAND_EDGES_HZ.partition_point(|&edge| f64::from(edge) <= hz) - 1;
            result.band_power[band] += power / total;
            centroid += hz * (power / total);
            if power > max {
                max = power;
                result.dominant_hz = Some(hz);
            }
        }
        result.centroid_hz = Some(centroid);
        (result, tonality)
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
