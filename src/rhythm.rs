//! Extract sparse attacks as PCM arrives, then look for recurring intervals
//! and select a sequence of observed attacks when the track ends.

mod pulse;

use crate::spectrum::Fft;
use crate::texture::{OnsetCorrelation, Texture};
use crate::{SILENCE_PEAK, Spectrum};
use std::f64::consts::TAU;

const MIN_BEATS: usize = 4;

/// Track-level rhythm. Times are measured from the start of the input.
#[derive(Debug, Default, PartialEq)]
pub struct Rhythm {
    /// Representative tempo in beats per minute (40–240), if supported by the input.
    pub bpm: Option<f64>,
    /// Relative periodicity from 0 to 1. Zero means no accepted tempo.
    pub confidence: f64,
    /// Detected beats in ascending order, in zero-based PCM frames.
    /// Divide by the sample rate for seconds. Missing beats are not synthesized.
    pub beat_frames: Vec<u64>,
}

struct Onset {
    frame: u64,
    strength: f64,
    peak: f32,
}

pub(crate) struct RhythmAnalyzer {
    rate: u32,
    channels: usize,
    stride: u32,
    subframe: u32,
    filled: usize,
    hop: usize,
    samples: Vec<f64>,
    peaks: Vec<(f32, u64)>,
    window: Vec<f64>,
    fft: Fft,
    power: Vec<f64>,
    previous: Vec<f64>,
    history: [f64; 5],
    onsets: Vec<Onset>,
    correlation: OnsetCorrelation,
}

impl RhythmAnalyzer {
    pub(crate) fn new(rate: u32, channels: u16) -> Self {
        let channels = usize::from(channels);
        // Sum short blocks per channel for the transient detector only.
        // Use a ~10 ms hop with a centered Hann window and retain the
        // original PCM position of each block's peak for reporting.
        let stride = (rate / 11_025).max(1);
        let hop = (f64::from(rate) / f64::from(stride) / 100.0)
            .round()
            .max(2.0) as usize;
        let n = (2 * hop).next_power_of_two();
        Self {
            rate,
            channels,
            stride,
            subframe: 0,
            filled: n / 2,
            hop,
            samples: vec![0.0; n * channels],
            peaks: vec![(0.0, 0); n],
            window: (0..n)
                .map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())
                .collect(),
            fft: Fft::new(n),
            power: vec![0.0; n / 2 + 1],
            previous: vec![0.0; n / 2 + 1],
            history: [0.0; 5],
            onsets: Vec::new(),
            correlation: OnsetCorrelation::new(),
        }
    }

    pub(crate) fn push(&mut self, frame: &[f32], peak: f32, index: u64) {
        let offset = self.filled * self.channels;
        for (sum, &sample) in self.samples[offset..].iter_mut().zip(frame) {
            *sum += f64::from(sample);
        }
        if peak > self.peaks[self.filled].0 {
            self.peaks[self.filled] = (peak, index);
        }
        self.subframe += 1;
        if self.subframe == self.stride {
            self.subframe = 0;
            self.filled += 1;
            if self.filled == self.window.len() {
                self.analyze_window(None);
            }
        }
    }

    fn analyze_window(&mut self, tail_reference: Option<f32>) {
        let n = self.window.len();
        self.power.fill(0.0);
        for ch in 0..self.channels {
            let input = self
                .samples
                .chunks_exact(self.channels)
                .zip(&self.window)
                .map(|(samples, w)| samples[ch] * w);
            self.fft.add_power(input, &mut self.power);
        }
        // Compress magnitude before taking positive differences. Compare
        // with the strongest previous neighbor to tolerate small pitch shifts.
        let mut strongest = 0.0_f64;
        for x in &mut self.power {
            *x = x.sqrt().sqrt();
            strongest = strongest.max(*x);
        }
        let flux: f64 = self
            .previous
            .windows(3)
            .zip(&self.power[1..])
            .map(|(band, &value)| (value - band[0].max(band[1]).max(band[2])).max(0.0))
            .sum();
        let cut = tail_reference.is_some_and(|before| !self.has_tail_attack(before));
        std::mem::swap(&mut self.previous, &mut self.power);
        // Suppress the recent noise floor and small changes in steady tones.
        let background = self.history.iter().sum::<f64>() / self.history.len() as f64;
        let strength = (flux - 0.7 * background).max(0.0);
        self.correlation.push(if cut { 0.0 } else { strength });
        self.history.rotate_left(1);
        self.history[self.history.len() - 1] = flux;
        if !cut && strength > 0.16 * strongest {
            self.record_attack(strength);
        }

        self.samples.copy_within(self.hop * self.channels.., 0);
        self.samples[(n - self.hop) * self.channels..].fill(0.0);
        self.peaks.copy_within(self.hop.., 0);
        self.peaks[n - self.hop..].fill((0.0, 0));
        self.filled = self.filled.saturating_sub(self.hop);
    }

    fn has_tail_attack(&self, before: f32) -> bool {
        // Padding a cut through a held note can create broadband flux. Require
        // a clear rise in energy or in the unpadded PCM peaks. The latter also
        // catches a single-sample attack on the very last frame.
        let energy = |bins: &[f64]| bins.iter().map(|v| v.powi(4)).sum::<f64>();
        energy(&self.power) > 4.0 * energy(&self.previous)
            || self.peaks[..self.filled].iter().any(|p| p.0 > 3.0 * before)
    }

    fn record_attack(&mut self, strength: f64) {
        let n = self.window.len();
        let (peak, frame) = self.peaks[n / 2 - self.hop..n / 2 + self.hop]
            .iter()
            .copied()
            .fold((0.0, 0), |best, x| if x.0 > best.0 { x } else { best });
        if peak <= SILENCE_PEAK {
            return;
        }
        // Merge consecutive responses within 60 ms of the same attack.
        let strength = strength * f64::from(peak).sqrt().sqrt();
        let separation = (u64::from(self.rate) * 60).div_ceil(1000);
        let onset = Onset {
            frame,
            strength,
            peak,
        };
        match self.onsets.last_mut() {
            Some(last) if frame - last.frame < separation => {
                if strength > last.strength {
                    *last = onset;
                }
            }
            _ => self.onsets.push(onset),
        }
    }

    pub(crate) fn finish(mut self, spectrum: &Spectrum, texture: &mut Texture) -> (Rhythm, usize) {
        if self.subframe > 0 {
            self.filled += 1;
        }
        // Keep one reference from the overlapping audio. Recomputing it as
        // we flush would compare the last peaks against the padding itself.
        let before = self.peaks[..self.window.len() / 2]
            .iter()
            .map(|p| p.0)
            .fold(0.0, f32::max);
        while self.filled > self.window.len() / 2 - self.hop {
            self.analyze_window(Some(before));
        }

        let hop = self.hop as f64 * f64::from(self.stride) / f64::from(self.rate);
        texture.onset_correlation = self.correlation.finish(hop);
        // Near DC or Nyquist the carrier itself can look like repeated
        // attacks in a short energy envelope.
        let nyquist = f64::from(self.rate) / 2.0;
        if self.onsets.is_empty()
            || self.rate < 100
            || spectrum
                .centroid_hz
                .is_none_or(|hz| hz < 10.0 || nyquist - hz < 10.0)
        {
            return (Rhythm::default(), 0);
        }

        // Scale by the 90th percentile and compress dynamics so a softer
        // snare between strong kicks can still support the faster pulse.
        let mut strengths: Vec<_> = self.onsets.iter().map(|o| o.strength).collect();
        let max = strengths.iter().copied().fold(0.0, f64::max);
        let floor = 0.1 * max;
        let strong = strengths.iter().filter(|&&v| v > floor).count();
        if strong < MIN_BEATS {
            return (Rhythm::default(), strong);
        }
        let index = (strengths.len() - 1) * 9 / 10;
        let scale = *strengths.select_nth_unstable_by(index, f64::total_cmp).1;
        self.onsets.retain_mut(|onset| {
            // A sparse clip has little evidence over multiple bars. Use only
            // the attacks that qualified it for tempo detection, so beating
            // between sustained notes cannot supply extra subdivisions.
            if strong <= 2 * MIN_BEATS && onset.strength <= floor {
                return false;
            }
            onset.strength = (onset.strength / scale).min(1.0).sqrt();
            onset.strength >= 0.10
        });

        // Even aperiodic attacks contribute to activity and density.
        let rhythm = pulse::detect(&self.onsets, self.rate);
        (
            rhythm,
            self.onsets.iter().filter(|o| o.strength >= 0.45).count(),
        )
    }
}
