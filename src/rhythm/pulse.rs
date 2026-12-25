//! Estimate a representative period, then follow its phase through the track.

use super::{MIN_BEATS, Onset, Rhythm};

pub(super) fn detect(onsets: &[Onset], rate: u32) -> Rhythm {
    if onsets.len() < MIN_BEATS {
        return Rhythm::default();
    }
    let span = (onsets[onsets.len() - 1].frame - onsets[0].frame) as f64 / f64::from(rate);
    // Fade out the short-clip correction over the last third of the lag
    // horizon (8–12 seconds). A cut often begins midway through a beat.
    let horizon = (MAX_PERIOD * MULTIPLES) as f64 / 1000.0;
    let short = (3.0 * (1.0 - span / horizon)).clamp(0.0, 1.0);
    estimate_period(onsets, rate, span, short)
        .map(|(period, confidence)| {
            track_beats(onsets, rate, period, confidence, 4.0 * (1.0 - short))
        })
        .unwrap_or_default()
}

// Periods and inter-attack distances in milliseconds.
const MIN_PERIOD: usize = 250;
const MAX_PERIOD: usize = 1500;
const RADIUS: usize = 48;
const MULTIPLES: usize = 8;

// An unambiguous train of loud attacks is better evidence than its
// half/double tempo. Allow occasional rests spanning up to three beats.
fn regular_pulse(onsets: &[Onset], rate: u32) -> Option<usize> {
    let peak = onsets.iter().map(|o| o.peak).fold(0.0, f32::max);
    let strong = onsets
        .iter()
        .filter(|o| o.peak >= 0.5 * peak && o.strength > 0.20);
    let mut gaps: Vec<_> = strong
        .clone()
        .zip(strong.skip(1))
        .map(|(a, b)| (b.frame - a.frame) as f64 * 1000.0 / f64::from(rate))
        .collect();
    if gaps.len() < MIN_BEATS - 1 {
        return None;
    }
    let half = gaps.len() / 2;
    let period = *gaps.select_nth_unstable_by(half, f64::total_cmp).1;
    let aligned = gaps
        .iter()
        .filter(|&&d| {
            let steps = (d / period).round();
            (1.0..=3.0).contains(&steps) && (d - steps * period).abs() < (0.18 * period).min(60.0)
        })
        .count();
    if aligned * 3 < gaps.len() * 2 || !(220.0..=1550.0).contains(&period) {
        return None;
    }
    Some((period.round() as usize).clamp(MIN_PERIOD, MAX_PERIOD))
}

// Weighted autocorrelation of sparse attacks. Capping the lag makes
// the work per attack independent of the total track length.
fn autocorrelation(onsets: &[Onset], rate: u32) -> Vec<f64> {
    let mut intervals = vec![0.0; MAX_PERIOD * MULTIPLES + RADIUS + 1];
    let mut energy = 0.0;
    for (i, onset) in onsets.iter().enumerate() {
        energy += onset.strength.powi(2);
        for prev in onsets[..i].iter().rev() {
            let dt =
                ((onset.frame - prev.frame) as f64 * 1000.0 / f64::from(rate)).round() as usize;
            let Some(bin) = intervals.get_mut(dt) else {
                break;
            };
            *bin += prev.strength * onset.strength;
        }
    }
    // Smooth interval counts to allow for performance timing variation.
    let kernel: Vec<_> = (0..2 * RADIUS + 1)
        .map(|k| 1.0 - (k.abs_diff(RADIUS) as f64 / RADIUS as f64).powi(2))
        .collect();
    let mut ac = vec![0.0; MAX_PERIOD * MULTIPLES + 1];
    for (v, chunk) in ac[RADIUS..].iter_mut().zip(intervals.windows(kernel.len())) {
        *v = chunk.iter().zip(&kernel).map(|(x, w)| x * w).sum::<f64>() / energy;
    }
    ac
}

fn estimate_period(onsets: &[Onset], rate: u32, span: f64, short: f64) -> Option<(f64, f64)> {
    let ac = autocorrelation(onsets, rate);
    let background = &ac[MIN_PERIOD..MAX_PERIOD];
    let baseline = background.iter().sum::<f64>() / background.len() as f64;
    // A lag of t ms can only be observed over the remaining span. Without
    // correcting for this, faster candidates get more pairs on short clips.
    let loss = short / (1000.0 * span);
    let overlap = |t: usize| (1.0 - t as f64 * loss).max(0.0);
    let pulse = |p: usize| {
        let support = overlap(p) + overlap(2 * p) + 0.5 * overlap(3 * p) + 0.8 * overlap(4 * p);
        // Limit the correction to 2x for the confidence estimate.
        (ac[p] + ac[2 * p] + 0.5 * ac[3 * p] + 0.8 * ac[4 * p]) / support.max(1.65)
    };
    let merit = |p: usize| {
        // Prefer repeated evidence across eight beats, particularly the
        // fourth and eighth. A broad prior around 120 BPM helps resolve
        // competing meters when subdivisions are just as strong.
        let recurring = (1..=MULTIPLES).map(|i| ac[p * i]).sum::<f64>() / MULTIPLES as f64;
        let bars = (ac[4 * p] + ac[8 * p]) * 0.5;
        let offbeat = ((ac[p / 2] + ac[3 * p / 2]) * 0.5 - baseline).max(0.0);
        let prior = 1.0 / (1.0 + 0.9 * (p as f64 / 500.0).log2().powi(2));
        let mut score = recurring + 0.5 * bars;
        if short > 0.0 {
            // Use the same lag weights as the score. Keep one eighth of
            // the full support and cap the gain for barely observed lags.
            let available = (1..=MULTIPLES).map(|i| overlap(i * p)).sum::<f64>();
            let fraction = (available + 2.0 * (overlap(4 * p) + overlap(8 * p))) / 12.0;
            score /= (0.125 + 0.875 * fraction).max(0.25);
        }
        (score - 1.5 * baseline + 0.3 * offbeat) * (0.5 + prior)
    };
    let candidate = (MIN_PERIOD..=MAX_PERIOD)
        .map(|p| (p, merit(p)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let best = regular_pulse(onsets, rate)
        .and_then(|d| {
            (d.saturating_sub(30).max(MIN_PERIOD)..=(d + 30).min(MAX_PERIOD))
                .max_by(|&a, &b| pulse(a).total_cmp(&pulse(b)))
        })
        .filter(|&d| pulse(d) > 0.3)
        .unwrap_or(candidate);
    // Normalize background and direct evidence for the same loss of pairs.
    // On brief clips require both repeated and direct support.
    let baseline = baseline / overlap((MIN_PERIOD + MAX_PERIOD) / 2).max(0.4);
    let contrast = |value: f64| ((value - baseline) / (1.0 - baseline).max(0.01)).clamp(0.0, 1.0);
    let evidence = contrast(pulse(best));
    let confidence = (evidence + contrast(ac[best] / overlap(best).max(0.5))) * 0.5;
    let threshold = ((0.5 + 0.05 * short) / span.sqrt()).clamp(0.055, 0.45);
    if evidence < threshold || confidence < short * threshold {
        return None;
    }
    Some((best as f64 * f64::from(rate) / 1000.0, confidence))
}

const PHASES: usize = 48;
const SECTION_BEATS: f64 = 8.0;

fn phase_delta(a: usize, b: usize) -> f64 {
    let d = a.abs_diff(b);
    d.min(PHASES - d) as f64 / PHASES as f64
}

struct Segment {
    range: std::ops::Range<usize>,
    parent: [u8; PHASES],
}

fn phase_error(frame: u64, phase: usize, period: f64) -> f64 {
    let position = frame as f64 / period - phase as f64 / PHASES as f64;
    (position - position.round()).abs() * period
}

// Dynamic programming over quantized phases. A bounded transition cost
// lets the tracker recover after a rest while discouraging sudden jumps.
fn best_path(onsets: &[Onset], period: f64, tolerance: f64, initial: f64) -> (Vec<Segment>, usize) {
    let mut parts = Vec::new();
    let mut prev = [0.0; PHASES];
    let mut first = 0;
    while first < onsets.len() {
        let begin = onsets[first].frame;
        let last = first
            + onsets[first..]
                .partition_point(|o| ((o.frame - begin) as f64) < SECTION_BEATS * period);
        let mut scores = [0.0; PHASES];
        let mut parent = [0; PHASES];
        for (k, s) in scores.iter_mut().enumerate() {
            let mut prior = f64::NEG_INFINITY;
            for (i, &v) in prev.iter().enumerate() {
                let cost = (1.5 * (phase_delta(k, i) / 0.10).powi(2)).min(4.0);
                if v - cost > prior {
                    prior = v - cost;
                    parent[k] = i as u8;
                }
            }
            *s = prior;
            for (i, o) in onsets[first..last].iter().enumerate() {
                let error = phase_error(o.frame, k, period) / tolerance;
                // The first attack is a phase cue, not a mandatory beat.
                let boost = if first + i == 0 { initial } else { 0.0 };
                *s += (o.strength + boost) * (1.0 - error.powi(2)).max(0.0);
            }
        }
        parts.push(Segment {
            range: first..last,
            parent,
        });
        prev = scores;
        first = last;
    }
    let k = (0..PHASES)
        .max_by(|&a, &b| prev[a].total_cmp(&prev[b]))
        .unwrap();
    (parts, k)
}

fn track_beats(onsets: &[Onset], rate: u32, period: f64, confidence: f64, initial: f64) -> Rhythm {
    let tolerance = (period * 0.2).min(f64::from(rate) * 0.075);
    let (parts, mut phase) = best_path(onsets, period, tolerance, initial);
    // Backtrack, selecting observed attacks only. If two attacks compete
    // for a beat, keep the stronger one after discounting timing error.
    let mut beats = Vec::new();
    for part in parts.into_iter().rev() {
        for o in onsets[part.range].iter().rev() {
            let err = phase_error(o.frame, phase, period);
            if err <= tolerance {
                let score = o.strength * (1.0 - 0.8 * (err / tolerance).powi(2));
                if let Some((frame, weight)) = beats.last_mut() {
                    if ((*frame - o.frame) as f64) < 0.5 * period {
                        if score > *weight {
                            *frame = o.frame;
                            *weight = score;
                        }
                        continue;
                    }
                }
                beats.push((o.frame, score));
            }
        }
        phase = usize::from(part.parent[phase]);
    }
    beats.reverse();

    // Ignore isolated hits. Refine the millisecond estimate using exact
    // frame distances within runs, counting missing pulses across short gaps.
    let mut beat_frames = Vec::new();
    let mut elapsed = 0;
    let mut intervals = 0;
    for run in beats.chunk_by(|a, b| ((b.0 - a.0) as f64) < 4.5 * period) {
        if run.len() < MIN_BEATS {
            continue;
        }
        for w in run.windows(2) {
            let gap = w[1].0 - w[0].0;
            elapsed += gap;
            intervals += (gap as f64 / period).round() as u64;
        }
        beat_frames.extend(run.iter().map(|o| o.0));
    }
    if intervals == 0 {
        return Rhythm::default();
    }
    let bpm = (60.0 * f64::from(rate) * intervals as f64 / elapsed as f64).clamp(40.0, 240.0);
    Rhythm {
        bpm: Some(bpm),
        confidence,
        beat_frames,
    }
}
