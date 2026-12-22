//! Extract sparse attacks as PCM arrives, then look for recurring intervals
//! and select a sequence of observed attacks when the track ends.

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

#[derive(Default)]
struct Filter {
    low: f64,
    mid_low: f64,
}

struct Onset {
    frame: u64,
    strength: f64,
}

pub(crate) struct RhythmAnalyzer {
    rate: u32,
    hop: u32,
    filters: Vec<Filter>,
    low_coeff: f64,
    mid_coeff: f64,
    energy: [f64; 3],
    history: [[f64; 3]; 5],
    peak: f32,
    peak_frame: u64,
    filled: u32,
    onsets: Vec<Onset>,
}

impl RhythmAnalyzer {
    pub(crate) fn new(rate: u32, channels: u16) -> Self {
        let coefficient = |hz: f64| 1.0 - (-TAU * hz / f64::from(rate)).exp();
        Self {
            rate,
            hop: (f64::from(rate) / 100.0).round().max(1.0) as u32,
            filters: (0..channels).map(|_| Filter::default()).collect(),
            low_coeff: coefficient(180.0),
            mid_coeff: coefficient(2_000.0),
            energy: [0.0; 3],
            history: [[0.0; 3]; 5],
            peak: 0.0,
            peak_frame: 0,
            filled: 0,
            onsets: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, samples: &[f32], peak: f32, frame: u64) {
        // Independent channel filters preserve opposite-polarity transients.
        for (filter, &sample) in self.filters.iter_mut().zip(samples) {
            let x = f64::from(sample);
            filter.low += self.low_coeff * (x - filter.low);
            filter.mid_low += self.mid_coeff * (x - filter.mid_low);
            self.energy[0] += filter.low.powi(2);
            self.energy[1] += (filter.mid_low - filter.low).powi(2);
            self.energy[2] += (x - filter.mid_low).powi(2);
        }
        if peak > self.peak {
            self.peak = peak;
            self.peak_frame = frame;
        }
        self.filled += 1;
        if self.filled == self.hop {
            self.end_hop();
        }
    }

    fn end_hop(&mut self) {
        // Positive changes in three bands over ~10 ms, relative to the
        // strongest of the previous five hops. Suppress small fluctuations.
        let levels = self.energy.map(f64::sqrt);
        let mut strength = 0.0;
        for (i, level) in levels.iter().enumerate() {
            let recent = self.history.iter().map(|h| h[i]).fold(0.0, f64::max);
            strength += (level - recent * 1.15).max(0.0);
        }
        self.history.rotate_left(1);
        self.history[4] = levels;
        if strength > 0.0 && self.peak > SILENCE_PEAK {
            let onset = Onset {
                frame: self.peak_frame,
                strength,
            };
            // Keep a single attack for each short burst.
            let separation = (u64::from(self.rate) * 70).div_ceil(1000);
            match self.onsets.last_mut() {
                Some(last) if onset.frame - last.frame < separation => {
                    if onset.strength > last.strength {
                        *last = onset;
                    }
                }
                _ => self.onsets.push(onset),
            }
        }
        self.energy = [0.0; 3];
        self.peak = 0.0;
        self.filled = 0;
    }

    pub(crate) fn finish(mut self, spectrum: &Spectrum) -> (Rhythm, usize) {
        if self.filled > 0 {
            self.end_hop();
        }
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
        let index = (strengths.len() - 1) * 9 / 10;
        let scale = *strengths.select_nth_unstable_by(index, f64::total_cmp).1;
        self.onsets.retain_mut(|onset| {
            onset.strength = (onset.strength / scale).min(1.0).powf(0.7);
            onset.strength >= 0.16
        });

        // Even aperiodic attacks contribute to activity and density.
        let rhythm = estimate_period(&self.onsets, self.rate)
            .map(|(period, confidence)| track_beats(&self.onsets, self.rate, period, confidence))
            .unwrap_or_default();
        (rhythm, self.onsets.len())
    }
}

// Periods in milliseconds. The histogram is a sparse autocorrelation of the
// onset strengths. Only pairs within three of the longest periods can vote.
const MIN_PERIOD: usize = 250;
const MAX_PERIOD: usize = 1500;
const RADIUS: usize = 30;

fn estimate_period(onsets: &[Onset], rate: u32) -> Option<(f64, f64)> {
    if onsets.len() < MIN_BEATS {
        return None;
    }
    let mut histogram = vec![0.0; MAX_PERIOD * 3 + RADIUS + 1];
    let mut energy = 0.0;
    for (i, onset) in onsets.iter().enumerate() {
        energy += onset.strength.powi(2);
        for prev in onsets[..i].iter().rev() {
            let ms = (onset.frame - prev.frame) as f64 * 1000.0 / f64::from(rate);
            let Some(bin) = histogram.get_mut(ms.round() as usize) else {
                break;
            };
            *bin += onset.strength * prev.strength;
        }
    }

    // Tolerate small timing variations and look for reinforcement two and
    // three beats later. Compare with the background to reject random peaks.
    let support = |ms: usize| {
        histogram[ms - RADIUS..=ms + RADIUS]
            .iter()
            .enumerate()
            .map(|(i, count)| count * (1.0 - (i.abs_diff(RADIUS) as f64 / RADIUS as f64).powi(2)))
            .sum::<f64>()
    };
    let score = |p| (support(p) + 0.5 * support(2 * p) + 0.25 * support(3 * p)) / (1.75 * energy);
    let mut best = MIN_PERIOD;
    let mut peak = 0.0;
    let mut sum = 0.0;
    for p in MIN_PERIOD..=MAX_PERIOD {
        let value = score(p);
        sum += value;
        if value > peak {
            peak = value;
            best = p;
        }
    }
    let background = sum / (MAX_PERIOD - MIN_PERIOD + 1) as f64;
    // Accents every two or three beats can outscore the individual beats.
    // Prefer a subdivision only when its support is close to the peak.
    for divisor in [3, 2] {
        let shorter = (best + divisor / 2) / divisor;
        if shorter >= MIN_PERIOD && score(shorter) >= 0.92 * peak {
            best = shorter;
            break;
        }
    }
    let confidence = ((score(best) - background) / (1.0 - background).max(0.01)).clamp(0.0, 1.0);
    (confidence >= 0.22).then_some((best as f64 * f64::from(rate) / 1000.0, confidence))
}

struct Link {
    score: f64,
    previous: Option<usize>,
}

fn track_beats(onsets: &[Onset], rate: u32, period: f64, confidence: f64) -> Rhythm {
    // Dynamic programming over actual attacks. Reward strength and timing,
    // allowing a missing pulse without inventing a beat in the gap.
    let tolerance = (period * 0.12).min(f64::from(rate) * 0.065);
    let max_gap = 2.0 * period + tolerance;
    let mut links = Vec::<Link>::with_capacity(onsets.len());
    let mut beats = Vec::new();
    let mut elapsed = 0;
    let mut intervals = 0;
    let mut start = 0;
    while start < onsets.len() {
        // Once the best chain can no longer reach the next onset, commit
        // it and reconsider the remaining attacks as a new passage.
        let mut best = start;
        links.truncate(start);
        for (i, onset) in onsets.iter().enumerate().skip(start) {
            if (onset.frame - onsets[best].frame) as f64 > max_gap {
                break;
            }
            let mut link = Link {
                score: onset.strength,
                previous: None,
            };
            for j in (start..i).rev() {
                let gap = (onset.frame - onsets[j].frame) as f64;
                if gap > max_gap {
                    break;
                }
                let steps = (gap / period).round();
                let error = (gap - steps * period) / tolerance;
                if steps < 1.0 || error.abs() > 1.0 {
                    continue;
                }
                let score = links[j].score + onset.strength - error.powi(2) - 0.5 * (steps - 1.0);
                if score > link.score {
                    link = Link {
                        score,
                        previous: Some(j),
                    };
                }
            }
            links.push(link);
            if links[i].score > links[best].score {
                best = i;
            }
        }

        let offset = beats.len();
        let mut current = Some(best);
        while let Some(i) = current {
            beats.push(onsets[i].frame);
            current = links[i].previous;
        }
        let run = &mut beats[offset..];
        if run.len() >= MIN_BEATS {
            run.reverse();
            for pair in run.windows(2) {
                let gap = pair[1] - pair[0];
                elapsed += gap;
                intervals += (gap as f64 / period).round() as u64;
            }
        } else {
            beats.truncate(offset);
        }
        start = best + 1;
    }

    if beats.is_empty() {
        return Rhythm::default();
    }
    // Use the original frame positions for sub-millisecond precision.
    // Only within-run gaps contribute, so long rests don't slow the estimate.
    let bpm = 60.0 * f64::from(rate) * intervals as f64 / elapsed as f64;
    Rhythm {
        bpm: Some(bpm.clamp(40.0, 240.0)),
        confidence,
        beat_frames: beats,
    }
}
