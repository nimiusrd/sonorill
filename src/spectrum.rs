use crate::texture::{SpectralChange, Texture};
use crate::tonality::{
    ChromaAccumulator, KeyProfile, PHASES, SHORT_SECONDS, Tonality, needs_short_pass,
};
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

// Insert evenly spaced pitch windows between the regular transforms for
// the first few seconds only. Keep less than one hop of extra history.
// Neither the reported spectrum nor the public chroma uses these windows.
struct ShortPitch {
    previous: Vec<f64>,
    remaining: u64,
    chroma: ChromaAccumulator,
}

impl ShortPitch {
    const STEP: usize = HOP / PHASES;

    fn new(channels: usize, rate: u32) -> Self {
        Self {
            previous: vec![0.0; (HOP - Self::STEP) * channels],
            // Include the analyzer's left and right padding.
            remaining: (u64::from(rate) * SHORT_SECONDS).div_ceil(HOP as u64) + 1,
            chroma: ChromaAccumulator::default(),
        }
    }

    fn between<T: Copy + Into<f64>>(
        &mut self,
        samples: &[T],
        fft: &mut Fft,
        window: &[f64],
        power: &mut [f64],
        bin_hz: f64,
    ) {
        let channels = self.previous.len() / (HOP - Self::STEP);
        for phase in 0..PHASES - 1 {
            let history = &self.previous[phase * Self::STEP * channels..];
            if samples.is_empty() && history.iter().all(|&s| s == 0.0) {
                break;
            }
            power.fill(0.0);
            for ch in 0..channels {
                let past = history.chunks_exact(channels).map(|frame| frame[ch]);
                let current = samples.chunks_exact(channels).map(|frame| frame[ch].into());
                let input = past.chain(current).chain(std::iter::repeat(0.0));
                fft.add_power(window.iter().zip(input).map(|(w, x)| w * x), power);
            }
            self.chroma.add_window(power, bin_hz, true);
        }
        for (dst, src) in self.previous.iter_mut().zip(
            samples
                .iter()
                .skip(Self::STEP * channels)
                .copied()
                .map(Into::into)
                .chain(std::iter::repeat(0.0)),
        ) {
            *dst = src;
        }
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
    change: Option<SpectralChange>,
    profile: KeyProfile,
    short: Option<Box<ShortPitch>>,
}

impl SpectralAnalyzer {
    pub(crate) fn new(channels: usize, rate: u32, frames: Option<u64>) -> Self {
        Self::with_profile(channels, rate, frames, KeyProfile::Recording)
    }

    pub(crate) fn for_loop(channels: usize, rate: u32, frames: u64) -> Self {
        Self::with_profile(channels, rate, Some(frames), KeyProfile::Loop)
    }

    fn with_profile(channels: usize, rate: u32, frames: Option<u64>, profile: KeyProfile) -> Self {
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
            change: (profile == KeyProfile::Recording).then(|| SpectralChange::new(rate)),
            profile,
            short: frames
                .is_none_or(|n| needs_short_pass(rate, n))
                .then(|| Box::new(ShortPitch::new(channels, rate))),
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
        if let Some(short) = &mut self.short {
            if short.remaining == 0 {
                self.short = None;
            } else {
                short.remaining -= 1;
            }
        }
        if self.pitch_window.is_none() {
            if let Some(short) = &mut self.short {
                short.between(
                    &self.input,
                    &mut self.fft,
                    &self.window,
                    &mut self.window_power,
                    f64::from(self.rate) / FFT_SIZE as f64,
                );
            }
        }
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
        if let Some(change) = &mut self.change {
            change.push(&self.window_power);
        }
        if let Some(pitch) = &mut self.pitch_window {
            pitch.append_hop(&self.input, self.channels);
            if pitch.samples.len() == FFT_SIZE * self.channels {
                self.analyze_pitch_window();
            }
        } else {
            self.accumulate_pitch(f64::from(self.rate) / FFT_SIZE as f64);
        }
        self.input.copy_within(HOP * self.channels.., 0);
        self.filled = self.filled.saturating_sub(HOP);
    }

    fn accumulate_pitch(&mut self, bin_hz: f64) {
        let strengths = self.chroma.add_window(&self.window_power, bin_hz, false);
        if let Some(change) = &mut self.change {
            change.pitch.push(strengths);
        }
        if let Some(short) = &mut self.short {
            short.chroma.add_window(&self.window_power, bin_hz, true);
        }
    }

    fn analyze_pitch_window(&mut self) {
        if let Some(pitch) = &mut self.pitch_window {
            let bin_hz = f64::from(self.rate) / (FFT_SIZE * pitch.stride) as f64;
            if let Some(short) = &mut self.short {
                short.between(
                    &pitch.samples,
                    &mut self.fft,
                    &self.window,
                    &mut self.window_power,
                    bin_hz,
                );
            }
            pitch.analyze(
                &mut self.fft,
                self.channels,
                &self.window,
                &mut self.window_power,
            );
            self.accumulate_pitch(bin_hz);
        }
    }

    pub(crate) fn finish_loop(self, frames: u64) -> Tonality {
        self.finish(frames, &mut Texture::default()).1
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
        if let Some(change) = self.change {
            change.write_to(texture);
        }
        let mut result = Spectrum {
            dominant_hz: None,
            centroid_hz: None,
            band_power: [0.0; BAND_EDGES_HZ.len()],
        };
        let total: f64 = self.power.iter().sum();
        // The decimated FFT covers the same duration with fewer samples.
        let stride = self.pitch_window.as_ref().map_or(1, |p| p.stride);
        let dense = self
            .short
            .filter(|_| needs_short_pass(self.rate, frames))
            .map(|mut short| {
                // Complete windows whose left edges still contain real samples.
                let bin_hz = f64::from(self.rate) / (FFT_SIZE * stride) as f64;
                short.between(
                    &[] as &[f64],
                    &mut self.fft,
                    &self.window,
                    &mut self.window_power,
                    bin_hz,
                );
                short.chroma
            });
        let tonality = self.chroma.finish(
            frames,
            self.rate,
            total / stride as f64,
            dense,
            self.profile,
        );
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

    #[test]
    fn extra_pitch_windows_match_direct_zero_padding_at_both_boundaries() {
        let rate = 8000;
        for n in [HOP - 1, HOP, HOP * 3 + 123, rate as usize * 7] {
            let frames: Vec<_> = (0..n)
                .map(|i| {
                    let t = i as f64 * TAU / f64::from(rate);
                    [
                        (220. * t).sin() as f32,
                        ((261.63 * t).sin() + (329.63 * t).sin()) as f32,
                    ]
                })
                .collect();
            let mut stream = SpectralAnalyzer::new(2, rate, None);
            for frame in &frames {
                stream.push(frame);
            }
            let window = &stream.window;
            let mut fft = Fft::new(FFT_SIZE);
            let mut power = vec![0.0; FFT_SIZE / 2 + 1];
            let resolution = f64::from(rate) / FFT_SIZE as f64;
            let (mut ordinary, mut dense) =
                (ChromaAccumulator::default(), ChromaAccumulator::default());
            // Enumerate all windows touching a real sample directly, with
            // no reuse of a preceding window or of the streaming overlap.
            for end in (ShortPitch::STEP..n + FFT_SIZE).step_by(ShortPitch::STEP) {
                power.fill(0.0);
                for channel in 0..2 {
                    let input = window.iter().enumerate().map(|(i, w)| {
                        let sample = (i + end)
                            .checked_sub(FFT_SIZE)
                            .and_then(|j| frames.get(j))
                            .map_or(0.0, |frame| f64::from(frame[channel]));
                        sample * w
                    });
                    fft.add_power(input, &mut power);
                }
                dense.add_window(&power, resolution, true);
                if end.is_multiple_of(HOP) {
                    ordinary.add_window(&power, resolution, false);
                }
            }
            let expected = ordinary.finish(n as u64, rate, 0.0, Some(dense), KeyProfile::Recording);
            let (_, actual) = stream.finish(n as u64, &mut Texture::default());
            assert_eq!(actual, expected, "{n} frames");
        }
    }

    #[test]
    fn long_inputs_skip_the_extra_pass_or_discard_it_without_affecting_results() {
        for rate in [8000, 44100] {
            let n = u64::from(rate) * SHORT_SECONDS;
            let mut known = SpectralAnalyzer::new(1, rate, Some(n));
            let mut stream = SpectralAnalyzer::new(1, rate, None);
            assert!(known.short.is_none());
            assert!(stream.short.is_some());
            for i in 0..n {
                let t = i as f64 * TAU / f64::from(rate);
                let sample = [(220. * t).sin() as f32
                    + (261.63 * t).sin() as f32
                    + (329.63 * t).sin() as f32];
                known.push(&sample);
                stream.push(&sample);
            }
            let reference = known.finish(n, &mut Texture::default());
            assert_eq!(stream.finish(n, &mut Texture::default()), reference);
        }
    }
}
