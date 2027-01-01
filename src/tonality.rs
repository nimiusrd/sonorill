//! Fold spectral peaks into a track-level pitch-class distribution.

mod rescore;
mod triads;
mod tuning;

use std::fmt;
use std::ops::Range;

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

impl Tonality {
    /// Normalize a distribution in [PITCH_CLASSES] order and estimate a key.
    ///
    /// Use this to pool chroma from disjoint excerpts. The caller chooses
    /// how much each excerpt contributes. This scores the supplied balance
    /// directly, without additional compression. With PCM, prefer [crate::Analyzer],
    /// which can also use co-occurring notes, window levels and the ending.
    ///
    /// A negative or non-finite bin returns `None`. A valid distribution can
    /// still have no key. All-zero input gives [Tonality::default].
    ///
    /// ```
    /// let bins = [2., 0., 0., 0., 1., 0., 0., 1., 0., 0., 0., 0.];
    /// let tonality = sonorill::Tonality::from_chroma(bins).unwrap();
    /// assert_eq!(tonality.key.unwrap().to_string(), "C major");
    /// ```
    pub fn from_chroma(bins: [f64; 12]) -> Option<Self> {
        if bins.iter().any(|x| !x.is_finite() || *x < 0.0) {
            return None;
        }
        // Scale first so even a sum of several f64::MAX bins stays finite.
        let maximum = bins.iter().copied().fold(0.0, f64::max);
        if maximum == 0.0 {
            return Some(Self::default());
        }
        let scaled = bins.map(|x| x / maximum);
        let sum = scaled.iter().sum::<f64>();
        let chroma = scaled.map(|x| x / sum);
        Some(Self::summarize(chroma, None))
    }

    fn summarize(chroma: [f64; 12], audio: Option<Evidence<'_>>) -> Self {
        let estimate = estimate_key(&chroma, audio);
        Self {
            chroma,
            key: estimate.map(|(key, _)| key),
            confidence: estimate.map_or(0.0, |(_, confidence)| confidence),
        }
    }
}

/// Two disjoint excerpts of one recording, sampled by [crate::check_wav_key].
/// Agreement alone cannot establish that a key is correct.
#[derive(Debug, PartialEq)]
pub struct KeyCheck {
    /// Each estimate uses four time-ordered slices, one in each quarter of the track.
    pub estimates: [Tonality; 2],
}

impl KeyCheck {
    /// Return a key only when both estimates give the same tonic and mode.
    pub fn key(&self) -> Option<Key> {
        let [a, b] = &self.estimates;
        a.key.filter(|&key| b.key == Some(key))
    }

    /// Plan two disjoint excerpts for a seekable PCM source. Indices are in
    /// frames, before multiplying by the channel count. Each set contains
    /// exactly `budget` frames. Returns `None` if either set would need an
    /// empty slice or if the two sets would overlap.
    ///
    /// Feed each set to its own [crate::Analyzer] in order. Keep its tonality
    /// only, since joins disrupt timing and the concatenated time axis.
    ///
    /// ```
    /// let [a, b] = sonorill::KeyCheck::ranges(48, 8).unwrap();
    /// assert_eq!(a, [2..4, 20..22, 32..34, 38..40]);
    /// assert_eq!(b, [8..10, 14..16, 26..28, 44..46]);
    /// ```
    pub fn ranges(frames: u64, budget: u64) -> Option<[[Range<u64>; 4]; 2]> {
        if budget < 4 || budget > frames / 2 {
            return None;
        }
        let spare = frames - 2 * budget;
        // Divide the unused time into eight gaps, with half a gap at each end.
        // Round cumulative boundaries so fractional frames never accumulate.
        let portion = |total: u64, n: usize, d: u128| (u128::from(total) * n as u128 / d) as u64;
        Some(std::array::from_fn(|side| {
            std::array::from_fn(|i| {
                let before = portion(budget, i, 4);
                let size = portion(budget, i + 1, 4) - before;
                // A B B A B A A B gives both sets the same mean time and
                // spread on an evenly spaced grid, up to frame rounding.
                let order = if matches!(i, 1 | 2) { 1 - side } else { side };
                let gap = portion(spare, 4 * i + 1 + 2 * order, 16);
                let start = 2 * before + order as u64 * size + gap;
                start..start + size
            })
        }))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum KeyProfile {
    #[default]
    Recording,
    Loop,
}

#[derive(Clone, Copy)]
struct Evidence<'a> {
    signal: &'a ChromaAccumulator,
    seconds: f64,
    profile: KeyProfile,
}

impl Evidence<'_> {
    // The scale profiles compress differences in level. Restore some
    // evidence for the tonal center, equally for both modes of a root.
    fn tonic_support(self, chroma: &[f64; 12]) -> [f64; 12] {
        if self.profile == KeyProfile::Loop {
            // There is no cadence at the seam. A frequent bass note can
            // belong to another chord, so also look for its triad over
            // the cycle. Pool both thirds as alternatives for one chord tone.
            let bass = self.signal.bass.iter().sum::<f64>();
            let all = self.signal.roots.iter().sum::<f64>();
            if bass == 0.0 || all == 0.0 {
                return [0.0; 12];
            }
            let pairs = self.signal.partial.loop_support();
            return std::array::from_fn(|i| {
                let note = |n: usize| self.signal.roots[(i + n) % 12];
                let weight = tuning::ROOT_WEIGHT;
                let triad =
                    (weight * note(0) + note(3) + note(4) + note(7)) / ((weight + 2.0) * all);
                let support = (triad * self.signal.bass[i] / bass).sqrt();
                (tuning::TONIC_GAIN * (support - 1.0 / 12.0)).min(tuning::TONIC_LIMIT) + pairs[i]
            });
        }

        // A short excerpt can end anywhere in a progression. Fade in
        // over six seconds and split the vote with the entire recording.
        let context = ((self.seconds - 20.0) / 6.0).clamp(0.0, 1.0);
        let tail = self.signal.ending.iter().sum::<f64>();
        if context == 0.0 || tail == 0.0 {
            return [0.0; 12];
        }
        // Pairs draw on the whole recording and are less tied to a
        // particular cut than the ending. Give this vote more of its
        // weight early in the same fade, keeping both endpoints fixed.
        let weight = context.sqrt();
        let progression = self.signal.progression_support(context);
        std::array::from_fn(|i| {
            let prominence = 0.5 * (self.signal.ending[i] / tail + chroma[i]);
            let closing = (0.375 * (prominence - 1.0 / 12.0)).min(0.1);
            context * closing + weight * progression[i]
        })
    }

    // Signed support for major over minor at an already selected tonic.
    // Do not change the competition between roots (including relative keys).
    fn parallel_support(self, chroma: &[f64; 12], root: usize) -> f64 {
        let pitch = |n: usize| (root + n) % 12;
        let c = |n| chroma[pitch(n)];
        let signal = self.signal;
        let total = signal.bass.iter().sum::<f64>();
        if total == 0.0 {
            return 0.0;
        }
        let bass = |n| signal.bass[pitch(n)] / total;
        if self.profile == KeyProfile::Recording {
            // Keep short cuts and clear thirds out of this tie-break.
            let context = (self.seconds / 6.0 - 1.0).clamp(0.0, 1.0);
            let uncertain = (2.0 - c(3).max(c(4)) / 0.08).clamp(0.0, 1.0);
            let tail = signal.ending.iter().sum::<f64>();
            if context == 0.0 || uncertain == 0.0 || tail == 0.0 {
                return 0.0;
            }
            // An arbitrary cut can finish on an unrelated chord. Require
            // tonic support in the whole recording and bass, with the
            // tonic becoming more prominent towards the end.
            let end = |n| signal.ending[pitch(n)] / tail;
            let tonic = c(0).min(bass(0));
            let grounded = (8.0 * tonic - 1.0).clamp(0.0, 1.0);
            let arrival = (16.0 * (end(0) - c(0))).clamp(0.0, 1.0);
            // A raised seventh can occur in minor and a flat seventh in
            // major. Give more weight to the sixth in both views.
            let degree = |n| c(n) + end(n);
            let contrast = degree(9) - degree(8) + 0.5 * (degree(11) - degree(10));
            return context * uncertain * grounded * arrival * contrast.clamp(-0.2, 0.2);
        }

        let windows = signal.partial.cardinality.iter().sum::<f64>();
        if windows == 0.0 {
            return 0.0;
        }
        // A cycle has no meaningful ending. When a third is weak, check
        // which third actually carries the bass. Count just the excess of
        // each sixth over the opposing color tones. Without a third, a
        // leading tone in the bass can also disambiguate the flat seventh.
        let flat = c(8) + c(10);
        let sixth = (c(9) - flat).max(0.0) - (c(8) - c(9) - c(11)).max(0.0);
        // A borrowed sixth can outlast a clearly sounded third. Discount
        // only the sixth that contradicts a triad on the selected tonic.
        let triad = signal.triads.strength(root);
        let sixth = if sixth * triad < 0.0 {
            sixth * (1.0 - triad.abs())
        } else {
            sixth
        };
        let missing = (1.0 - (c(3) + c(4)) / tuning::THIRD_FLOOR).max(0.0);
        let leading = missing * (bass(11) - bass(8)).max(0.0);
        let mixed = (c(3).min(c(4)) / tuning::MIXED_FLOOR).min(1.0);
        // A clear third takes precedence over a conflicting sixth (e.g.
        // Dorian). Fade the extra evidence as peaks explain more
        // of the window power, unless the third is absent altogether.
        let coverage = signal.partial.pitched / windows;
        let diffuse = fade(coverage, tuning::MODE_START, tuning::MODE_END);
        let support = bass(4) - bass(3) + missing.max(diffuse) * tuning::SIXTH_WEIGHT * sixth;
        let independent = (1.0 - mixed) * tuning::MODE_GAIN * support;

        // A major third can also come from the tonic's fifth harmonic.
        // Discount it only with both thirds and a flat sixth or seventh.
        let conflict = tuning::CONFLICT_GAIN
            * (mixed * diffuse).powi(tuning::CONFLICT_POWER)
            * (flat / tuning::COLOR_FLOOR).min(1.0);
        (independent + tuning::LEADING_WEIGHT * leading - conflict)
            .clamp(-tuning::MODE_LIMIT, tuning::MODE_LIMIT)
    }

    // A brief third may lose to a longer color tone even before the
    // final vote. Only reconsider the mode at the selected loop tonic.
    fn triad_support(self, chroma: &[f64; 12], root: usize, rival: Mode) -> f64 {
        let c = |n: usize| chroma[(root + n) % 12];
        let contrast = self.signal.triads.strength(root);
        let (vote, third, other) = match rival {
            Mode::Major => (contrast, c(4), c(3)),
            Mode::Minor => (-contrast, c(3), c(4)),
        };
        if third <= other || third + other >= tuning::THIRD_FLOOR {
            return 0.0;
        }
        // Require the stronger peak to exceed three times the competing
        // peak plus the floor. Fade out when both thirds are present.
        let clear = (2.0 * vote - 1.0).max(0.0);
        let unmixed = (1.0 - other / tuning::MIXED_FLOOR).max(0.0);
        tuning::MODE_LIMIT * clear * unmixed
    }
}

const MIN_PEAK_SHARE: f64 = 0.01;
pub(crate) const SHORT_SECONDS: u64 = 8;
pub(crate) const PHASES: usize = 4;

fn minimum_key_frames(rate: u32) -> u64 {
    u64::from(rate).div_ceil(5)
}

pub(crate) fn needs_short_pass(rate: u32, frames: u64) -> bool {
    (minimum_key_frames(rate)..SHORT_SECONDS * u64::from(rate)).contains(&frames)
}

fn fade(value: f64, start: f64, end: f64) -> f64 {
    ((end - value) / (end - start)).clamp(0.0, 1.0)
}

impl KeyProfile {
    fn short_weight(self, seconds: f64) -> f64 {
        let width = match self {
            Self::Recording => 2.0,
            Self::Loop => tuning::FADE_SECONDS,
        };
        ((SHORT_SECONDS as f64 - seconds) / width).clamp(0.0, 1.0)
    }
}

#[derive(Default)]
pub(crate) struct ChromaAccumulator {
    profile: KeyProfile,
    weights: [f64; 12],
    roots: [f64; 12],
    ending: [f64; 12],
    bass: [f64; 12],
    partial: PartialChords,
    triads: triads::Triads,
    sustained: rescore::Sustained,
    peak_power: f64,
    peaks: Vec<(f64, f64)>,
}

impl ChromaAccumulator {
    pub(crate) fn new(profile: KeyProfile) -> Self {
        Self {
            profile,
            ..Self::default()
        }
    }

    // A prominent bass note may itself be the dominant. Compare its share
    // in the bass with the share of fifths actually built on that pitch.
    // IV and V in the bass support a key, a flat second opposes both modes.
    fn progression_support(&self, context: f64) -> [f64; 12] {
        let roots = self.roots.iter().sum::<f64>();
        let low = self.bass.iter().sum::<f64>();
        let fifths = self.partial.fifths.iter().sum::<f64>();
        let clarity = self.partial.progression_clarity();
        if roots == 0.0 || low == 0.0 || fifths == 0.0 || clarity == 0.0 {
            return [0.0; 12];
        }
        let limit = self.partial.progression_limit(context);
        // A few incidental pairs in a mostly single-note line carry little weight.
        let strength = fifths / (fifths + 0.08 * self.partial.pitched);
        std::array::from_fn(|i| {
            let root = |n: usize| self.roots[(i + n) % 12] / roots;
            let bass = |n: usize| self.bass[(i + n) % 12] / low;
            // Fade out if either pitch has less than 1/16 of the root evidence.
            let support = (16.0 * root(0).min(root(7))).min(1.0);
            let pairs = self.partial.fifths[i] / fifths;
            // Other bass notes are indirect evidence. Once a candidate
            // accounts for more than an even share of the fifths, let
            // the direct comparison with its own bass carry more weight.
            let indirect = (1.0 - 2.0 * (pairs - 1.0 / 12.0)).clamp(0.0, 1.0);
            let contrast = pairs - bass(0) + indirect * (bass(5) + bass(7) - 2.0 * bass(1));
            clarity * strength * support * (0.5 * contrast).clamp(-limit, limit)
        })
    }

    pub(crate) fn add_window(&mut self, power: &[f64], bin_hz: f64, dense: bool) -> [f64; 12] {
        let total: f64 = power.iter().sum();
        if total == 0.0 {
            // Silence interrupts a run, including in the dense pass.
            if self.profile == KeyProfile::Loop {
                self.sustained.add(&[0.0; 12], 0.0);
            }
            return [0.0; 12];
        }
        // Ignore diffuse energy and sidelobes of dominant tones, especially
        // where the input starts or ends partway through a window.
        let strongest = power.iter().copied().fold(0.0, f64::max);
        let threshold = (total * MIN_PEAK_SHARE).max(strongest * 0.04);
        // A peak crossing the floor in a neighboring window should not
        // disappear abruptly from the short-excerpt estimate. Keep the
        // original hard floor for the reported chroma and long tracks.
        let (soft, bass_floor) = match self.profile {
            KeyProfile::Recording => (0.5, 0.025),
            KeyProfile::Loop => (tuning::DENSE_FLOOR, tuning::BASS_FLOOR),
        };
        let floor = if dense { threshold * soft } else { threshold };
        // Visit accepted peaks by increasing frequency.
        self.peaks.clear();
        let mut folded = [0.0; 12];
        let mut bass = None;
        for (i, triple) in power.windows(3).enumerate() {
            let [left, center, right] = [triple[0], triple[1], triple[2]];
            if center < floor || center <= left || center < right {
                continue;
            }
            let [l, c, r] = [left, center, right].map(f64::sqrt);
            // For a sine window, the relative heights of the two side bins
            // give this fractional-bin correction for an isolated sinusoid.
            let offset = 1.5 * (r - l) / (l + 2.0 * c + r);
            let hz = (i as f64 + 1.0 + offset) * bin_hz;
            // Include the full half-semitone on either side of A1 and A7.
            let midi = 69.0 + 12.0 * (hz / 440.0).log2();
            let note = midi.round();
            if !(33.0..=105.0).contains(&note) {
                continue;
            }
            // A weaker peak near an integer multiple of a lower one can
            // introduce a false fifth or third. Octaves already fold together.
            let energy = left + center + right;
            let overtone = self.peaks.iter().any(|&(fundamental, power)| {
                let ratio = (hz / fundamental).round() as u32;
                (3..=12).contains(&ratio)
                    && !ratio.is_power_of_two()
                    && power >= 1.2 * energy
                    && (hz - f64::from(ratio) * fundamental).abs() < (0.012 * hz).max(1.5)
            });
            self.peaks.push((hz, energy));
            self.peak_power += center;

            // Downweight uncertain assignments near semitone boundaries.
            let tuning = 1.0 - 4.0 * (midi - note).powi(2);
            let weight = if overtone { 0.02 } else { 1.0 };
            let support = if dense {
                (center / threshold - soft).min(1.0)
            } else {
                1.0
            };
            let evidence = energy / total * tuning * weight * support;
            let class = note as usize % 12;
            folded[class] += evidence;
            // Peaks arrive low to high. Ignore weak leakage below a chord.
            if bass.is_none() && evidence >= bass_floor {
                bass = Some(class);
            }
        }
        // Compress the overall level more than the balance within a chord.
        let level = total.sqrt().sqrt().sqrt();
        if let Some(class) = bass {
            self.bass[class] += level * level;
        }
        // Keep a two-second half-life even with extra windows between hops.
        let phases = if dense { PHASES } else { 1 };
        let decay = (-0.25 / (bin_hz * phases as f64)).exp2();
        let strengths = folded.map(|energy| level * energy.powf(0.75));
        for (i, &strength) in strengths.iter().enumerate() {
            self.weights[i] += strength;
            // Co-occurring thirds and fifths give extra support to a possible
            // chord root in key estimation, without changing reported chroma.
            let third = folded[(i + 3) % 12] + folded[(i + 4) % 12];
            let fifth = folded[(i + 7) % 12];
            // Favor clearly sounded chords over quiet tails. After
            // accumulation we compress the per-class totals separately.
            let weight = strength * level * (1.0 + (fifth + 0.6 * third).sqrt().sqrt());
            self.roots[i] += weight;
            self.ending[i] = self.ending[i] * decay + weight;
        }
        if self.profile == KeyProfile::Loop {
            self.triads.add(&folded, level * level);
            self.sustained.add(&folded, level * level);
        }
        self.partial.add(folded, level * level);
        strengths
    }

    pub(crate) fn finish(
        mut self,
        frames: u64,
        rate: u32,
        reference_power: f64,
        dense: Option<Self>,
    ) -> Tonality {
        let total: f64 = self.weights.iter().sum();
        // Don't normalize a tiny amount of stop-band leakage to full scale.
        if total == 0.0 || self.peak_power < 0.001 * reference_power {
            return Tonality::default();
        }
        let chroma = self.weights.map(|x| x / total);
        // Keep chroma for short clips, but require at least 200 ms for a key.
        if frames < minimum_key_frames(rate) {
            return Tonality {
                chroma,
                ..Tonality::default()
            };
        }
        let seconds = frames as f64 / f64::from(rate);
        let weight = self.profile.short_weight(seconds);
        let mut distribution = chroma;
        if let Some(extra) = dense.filter(|_| weight > 0.0) {
            self.blend(&extra, weight);
            let sum = self.weights.iter().sum::<f64>();
            if sum > 0.0 {
                distribution = self.weights.map(|x| x / sum);
            }
        }
        let evidence = Evidence {
            signal: &self,
            seconds,
            profile: self.profile,
        };
        Tonality {
            chroma,
            ..Tonality::summarize(distribution, Some(evidence))
        }
    }

    // The dense pass visits each phase once. Scale by the number of
    // phases before cross-fading to the ordinary pass.
    fn blend(&mut self, dense: &Self, weight: f64) {
        let mix = |a: f64, b: f64| (1.0 - weight) * a + weight * (b / PHASES as f64);
        for i in 0..12 {
            self.weights[i] = mix(self.weights[i], dense.weights[i]);
            self.roots[i] = mix(self.roots[i], dense.roots[i]);
            self.ending[i] = mix(self.ending[i], dense.ending[i]);
            self.bass[i] = mix(self.bass[i], dense.bass[i]);
            self.partial.pairs[i] = mix(self.partial.pairs[i], dense.partial.pairs[i]);
            self.partial.fifths[i] = mix(self.partial.fifths[i], dense.partial.fifths[i]);
        }
        for (a, b) in self
            .partial
            .cardinality
            .iter_mut()
            .zip(dense.partial.cardinality)
        {
            *a = mix(*a, b);
        }
        self.partial.amplitude = mix(self.partial.amplitude, dense.partial.amplitude);
        self.partial.pitched = mix(self.partial.pitched, dense.partial.pitched);
        if self.profile == KeyProfile::Loop {
            self.triads.blend(&dense.triads, weight);
            self.sustained.blend(&dense.sustained, weight);
        }
    }

    // C major and A natural minor share all seven notes. Only when
    // this scale explains most of the chroma, use the lowest clear
    // note across windows to help distinguish the two tonics.
    fn loop_evidence(&self, chroma: &[f64; 12]) -> [f64; 12] {
        let total = self.bass.iter().sum::<f64>();
        if total == 0.0 {
            return [0.0; 12];
        }
        // Only count a bass line as evidence for supporting chords
        // to the extent that three or more notes sounded together.
        let windows = &self.partial.cardinality;
        let all = windows.iter().sum::<f64>();
        let chords = if all > 0.0 {
            windows[3..].iter().sum::<f64>() / all
        } else {
            0.0
        };
        std::array::from_fn(|major| {
            let minor = (major + 9) % 12;
            let scale = [0, 2, 4, 5, 7, 9, 11].map(|i| chroma[(major + i) % 12]);
            let shared = scale.iter().sum::<f64>();
            let concentration =
                (tuning::SCALE_SLOPE * shared - (tuning::SCALE_SLOPE - 1.0)).clamp(0.0, 1.0);
            // In a progression both tonics may get equal time. As all
            // seven degrees become clear, also compare bass support for
            // IV and V (F and G vs D and E). A missing degree keeps this
            // term out of isolated chords and pentatonic figures.
            let complete = (scale.into_iter().fold(1.0, f64::min) / tuning::DEGREE_FLOOR).min(1.0);
            let contrast = |n: usize| self.bass[(major + n) % 12] - self.bass[(minor + n) % 12];
            let support = (contrast(0)
                + chords * complete * tuning::CHORD_WEIGHT * (contrast(5) + contrast(7)))
                / total;
            concentration
                * (tuning::RELATIVE_GAIN * support)
                    .clamp(-tuning::RELATIVE_LIMIT, tuning::RELATIVE_LIMIT)
        })
    }

    fn refine_loop(&self, chroma: &[f64; 12], major: &mut [f64; 12], minor: &mut [f64; 12]) {
        for (i, change) in self.loop_evidence(chroma).into_iter().enumerate() {
            major[i] += change;
            minor[(i + 9) % 12] -= change;

            // A flat seventh can belong to a dominant seventh chord.
            // Let it favor minor only in a riff with a strong tonic and
            // no clear third of either kind.
            let parallel = rescore::penalty(chroma, i);
            major[i] -= parallel;
            minor[i] += parallel;
        }
    }

    fn relative_evidence(&self) -> [f64; 12] {
        let all = self.roots.iter().sum::<f64>();
        let tail = self.ending.iter().sum::<f64>();
        if all == 0.0 || tail == 0.0 {
            return [0.0; 12];
        }
        std::array::from_fn(|i| {
            // Index each pair by its major tonic. C major and A minor
            // share C and E in their tonic triads. G vs A distinguishes
            // them, with weaker support from F vs G# in G7 vs E7.
            let end = |n: usize| self.ending[(i + n) % 12] / tail;
            let close = end(7) - end(9) + 0.5 * (end(5) - end(8));
            // On the circle of fifths, C–G and D–A are the sides of
            // the path between these tonics. Retain whole-track evidence.
            let root = |n: usize| self.roots[(i + n) % 12] / all;
            close + 0.5 * (root(0) + root(7) - root(2) - root(9))
        })
    }
}

// A short excerpt need not end on its tonic. Keep evidence about pairs
// that actually sounded together, which the pooled chroma cannot recover.
#[derive(Default)]
struct PartialChords {
    pairs: [f64; 12],
    fifths: [f64; 12],
    amplitude: f64,
    pitched: f64,
    cardinality: [f64; 13],
}

impl PartialChords {
    fn add(&mut self, folded: [f64; 12], weight: f64) {
        let a = folded.map(f64::sqrt);
        // Count pitch classes above the peak picker's 1% power floor.
        // Loudness changes alone should not imply a different chord size.
        let notes = folded.iter().filter(|&&p| p > MIN_PEAK_SHARE).count();
        self.cardinality[notes] += weight;
        self.pitched += weight * folded.iter().sum::<f64>();
        for (i, pair) in self.pairs.iter_mut().enumerate() {
            // Geometric means require both notes of a minor third or a
            // perfect fifth, while tolerating different instrument levels.
            let third = a[i] * a[(i + 3) % 12];
            let fifth = a[i] * a[(i + 7) % 12];
            self.fifths[i] += weight * fifth;
            *pair += weight * (third.sqrt() + fifth.sqrt());
        }
        self.amplitude += weight * a.iter().sum::<f64>();
    }

    // Shrink the vote when a few pairs stand out in a largely monophonic signal.
    fn pair_mass(&self, shrink: f64) -> f64 {
        self.pairs.iter().sum::<f64>() + shrink * self.amplitude
    }

    fn coverage(&self) -> f64 {
        let total = self.cardinality.iter().sum::<f64>();
        if total == 0.0 {
            return 0.0;
        }
        (self.pitched / total).min(1.0)
    }

    fn crowded_share(&self) -> f64 {
        let total = self.cardinality.iter().sum::<f64>();
        if total == 0.0 {
            return 0.0;
        }
        self.cardinality[5..].iter().sum::<f64>() / total
    }

    // Discount the share of power explained by peaks by the fraction of
    // windows with at least five prominent notes. Fade in from 3/8 to 1/2.
    fn progression_clarity(&self) -> f64 {
        (8.0 * self.coverage() * (1.0 - self.crowded_share()) - 3.0).clamp(0.0, 1.0)
    }

    // In a crowded mix an incidental fifth can give a large contrast even
    // with good peak coverage. Cap only those strong votes more tightly
    // during the transition. Leave sparse pairs and longer excerpts alone.
    fn progression_limit(&self, context: f64) -> f64 {
        0.09375 * (1.0 - 4.0 * self.crowded_share() * (1.0 - context)).max(0.5)
    }

    fn loop_support(&self) -> [f64; 12] {
        let mass = self.pair_mass(tuning::PAIR_SHRINK);
        if mass == 0.0 {
            return [0.0; 12];
        }
        // Where peaks explain little of the power, check which notes
        // actually sounded together. Fade out as coverage improves.
        let diffuse = fade(self.coverage(), tuning::PAIR_START, tuning::PAIR_END);
        std::array::from_fn(|i| {
            let pair = |n: usize| self.pairs[(i + n) % 12] / mass;
            // For C, pairs rooted on C support the tonic, while pairs
            // on F may explain C as their fifth. Also compare
            // G and E, the two possible dominants in C major / A minor.
            let contrast = pair(0) - pair(5) + tuning::DOMINANT_WEIGHT * (pair(7) - pair(4));
            diffuse * (tuning::PAIR_GAIN * contrast).clamp(-tuning::PAIR_LIMIT, tuning::PAIR_LIMIT)
        })
    }

    fn refine(&self, major: &mut [f64; 12], minor: &mut [f64; 12], seconds: f64) {
        if KeyProfile::Recording.short_weight(seconds) == 0.0 || self.amplitude == 0.0 {
            return;
        }
        // Uniform voicings already give the profiles and cadence good
        // evidence. Fade out as one chord size accounts for 50–75% of
        // the weighted windows, and as the clip grows from 6 to 8 s.
        let peak = self.cardinality.iter().copied().fold(0.0, f64::max);
        let total = self.cardinality.iter().sum::<f64>();
        let share = peak / total;
        let variable = (3.0 - 4.0 * share).clamp(0.0, 1.0);
        let short = KeyProfile::Recording.short_weight(seconds);
        // Where peaks account for little power, missing chord tones
        // are weak counter-evidence. A smooth penalty reaches one at
        // half coverage and falls to 1/16 at three quarters.
        let missing = (2.0 * (1.0 - self.coverage())).powi(4);
        let mass = self.pair_mass(0.2);
        for (i, score) in major.iter_mut().enumerate() {
            let j = (i + 9) % 12;
            // For C major / A minor, contrast pairs starting on E and G
            // with those on B, G# and D. B–D can also occur in G major,
            // so give B less weight than the other notes of E7.
            let p = |n: usize| self.pairs[(i + n) % 12] / mass;
            let contrast = p(4) + p(7) - 0.5 * p(11) - p(8) - 1.5 * p(2);
            // Partly offset the tonic preference of the profiles. Both
            // A–C and A–E support Am. Restore that support when these
            // pairs dominate (25–50% of mass) or coverage is poor.
            let tonic = p(9);
            let restore = (8.0 * (tonic - 0.25)).max(missing).min(2.0);
            let balance = 1.25 * (contrast + 0.5 * (tonic - p(0)) - restore * tonic);
            let gap = (*score - minor[j]).abs();
            let change = short * variable * balance.clamp(-0.15, 0.15) / (1.0 + 3.0 * gap);
            *score += change;
            minor[j] -= change;
        }
    }
}

// Diatonic templates indexed by semitones from the tonic. Emphasize
// the tonic triad and admit both the natural and raised minor seventh.
const MAJOR: [f64; 12] = [3.75, 0.0, 2.0, 0.0, 3.0, 2.0, 0.0, 3.5, 0.0, 2.0, 0.0, 2.0];
const MINOR: [f64; 12] = [3.75, 0.0, 2.0, 3.0, 0.0, 2.0, 0.0, 3.5, 2.0, 0.0, 1.5, 1.0];

fn centered(values: &[f64; 12]) -> ([f64; 12], f64) {
    let mean = values.iter().sum::<f64>() / 12.0;
    let deviations = values.map(|v| v - mean);
    let norm = deviations.iter().map(|v| v * v).sum::<f64>().sqrt();
    (deviations, norm)
}

fn correlations(roots: &[f64; 12], norm: f64, mut profile: [f64; 12], bonus: f64) -> [f64; 12] {
    profile[0] += bonus;
    let (template, length) = centered(&profile);
    std::array::from_fn(|root| {
        template
            .iter()
            .enumerate()
            .map(|(i, weight)| weight * roots[(root + i) % 12])
            .sum::<f64>()
            / (norm * length)
    })
}

fn estimate_key(chroma: &[f64; 12], audio: Option<Evidence<'_>>) -> Option<(Key, f64)> {
    // Reject isolated notes, dyads and near-uniform distributions before
    // correlation, which would otherwise amplify tiny deviations.
    let (_, spread) = centered(chroma);
    let strongest = chroma.iter().copied().fold(0.0, f64::max);
    let cycle = audio.is_some_and(|a| a.profile == KeyProfile::Loop);
    let short = audio.map_or(0.0, |a| a.profile.short_weight(a.seconds));
    let (relief, increment) = if cycle {
        (tuning::MINIMUM_RELIEF, tuning::ROOT_INCREMENT)
    } else {
        (0.25, 0.1)
    };
    let minimum = (strongest * 0.08).max(0.04) * (1.0 - relief * short);
    let prominent = chroma.iter().filter(|&&x| x >= minimum).count();
    if spread < 0.08 || prominent < 3 {
        return None;
    }

    let (roots, bonus) = if let Some(Evidence { signal, .. }) = audio {
        // Compress sustained bass and lead lines after counting simultaneous notes.
        // A slightly larger exponent gives less influence to weak peaks
        // in short clips, where a single stray note can affect the profile.
        (signal.roots.map(|v| v.powf(0.4 + increment * short)), 0.0)
    } else {
        // A pooled histogram has lost the co-occurrences and the ending.
        // Give the tonic more weight in broad distributions.
        let diversity = 1.0 / chroma.iter().map(|v| v * v).sum::<f64>();
        (*chroma, 0.25 * (diversity - 6.0).max(0.0))
    };
    let (values, norm) = centered(&roots);
    if norm == 0.0 {
        return None;
    }
    let (maj, min) = if cycle {
        (tuning::LOOP_MAJOR, tuning::LOOP_MINOR)
    } else {
        (MAJOR, MINOR)
    };
    let mut major = correlations(&values, norm, maj, bonus);
    let mut minor = correlations(&values, norm, min, bonus);
    if let Some(audio) = audio.filter(|_| prominent > 3) {
        let signal = audio.signal;
        if cycle {
            signal.refine_loop(chroma, &mut major, &mut minor);
        } else {
            for (i, support) in signal.relative_evidence().into_iter().enumerate() {
                let j = (i + 9) % 12;
                // Reduce the influence of the ending as the profiles separate.
                // Bound each adjustment so a single chord cannot dominate.
                let gap = (major[i] - minor[j]).abs();
                let closing = 0.25 * (1.0 - 0.5 * short);
                let change = (closing * support / (1.0 + 10.0 * gap)).clamp(-0.05, 0.05);
                major[i] += change;
                minor[j] -= change;
            }
            signal.partial.refine(&mut major, &mut minor, audio.seconds);
        }
        for (i, support) in audio.tonic_support(chroma).into_iter().enumerate() {
            major[i] += support;
            minor[i] += support;
        }
    }

    let mut winner = None;
    let mut best = f64::NEG_INFINITY;
    let mut second = f64::NEG_INFINITY;
    for (mode, scores, third) in [(Mode::Major, major, 4), (Mode::Minor, minor, 3)] {
        for (root, &score) in scores.iter().enumerate() {
            // Three prominent notes must support a complete tonic triad.
            if prominent == 3
                && [0, third, 7]
                    .into_iter()
                    .any(|i| chroma[(root + i) % 12] < minimum)
            {
                continue;
            }
            if score > best {
                second = best;
                best = score;
                winner = Some((root, mode));
            } else if score > second {
                second = score;
            }
        }
    }
    let mut margin = best - second;
    if best < 0.5 || margin < 0.01 {
        return None;
    }
    let (root, mut mode) = winner?;
    if let Some(audio) = audio.filter(|_| prominent > 3) {
        // Require the rival to clear the same margin as the initial
        // decision. Resolving a conflict cannot increase confidence.
        let gap = (major[root] - minor[root]).abs();
        let support = audio.parallel_support(chroma, root);
        let (rival, advantage) = match mode {
            Mode::Major => (Mode::Minor, -support - gap),
            Mode::Minor => (Mode::Major, support - gap),
        };
        // The two votes compete against the original gap. Never add
        // the simultaneous triad to the sixth it already discounted.
        let advantage = if cycle && advantage < 0.01 {
            audio.triad_support(chroma, root, rival) - gap
        } else {
            advantage
        };
        // A new comparison replaces the original gap. Never add either
        // of the earlier challenges or undo an accepted reversal.
        let advantage = if cycle && rival == Mode::Major && advantage < 0.01 {
            rescore::major_margin(audio, chroma, root, gap)
        } else {
            advantage
        };
        if advantage >= 0.01 {
            mode = rival;
            margin = margin.min(advantage);
        }
    }
    let key = Key {
        tonic: PITCH_CLASSES[root],
        mode,
    };
    // Discount close calls until the top two fits differ by 0.2.
    let confidence = best * (margin / 0.2).min(1.0);
    Some((key, confidence.clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_notes_or_sounded_pairs_can_disambiguate_a_dominant() {
        // F and F# have the same weight. The compressed profile alone
        // favors G over C in both examples.
        for (profile, second, fifth) in [
            (KeyProfile::Recording, 6.0, 8.0),
            (KeyProfile::Loop, 3.0, 6.0),
        ] {
            let roots = [6., 0., second, 0., 4., 1., 1., fifth, 0., 3., 0., 3.];
            let total = roots.iter().sum::<f64>();
            let chroma = roots.map(|v| v / total);
            let mut signal = ChromaAccumulator {
                roots,
                ending: roots,
                ..Default::default()
            };
            let bass = [2., 0., 1., 0., 0., 2., 0., 5., 0., 0., 0., 0.];
            if profile == KeyProfile::Loop {
                signal.bass = bass;
            }
            let key = |signal: &ChromaAccumulator| {
                let evidence = Evidence {
                    signal,
                    seconds: 30.0,
                    profile,
                };
                estimate_key(&chroma, Some(evidence)).unwrap().0
            };
            assert_eq!(key(&signal).tonic, "G");
            if profile == KeyProfile::Recording {
                signal.bass = bass;
            }
            let mut pair = [0.0; 12];
            let level = if profile == KeyProfile::Loop {
                0.125
            } else {
                0.375
            };
            pair[0] = level;
            pair[7] = level;
            signal.partial.add(pair, 1.0);
            assert_eq!(
                key(&signal),
                Key {
                    tonic: "C",
                    mode: Mode::Major
                }
            );
        }
    }

    #[test]
    fn bass_progressions_require_a_supported_open_fifth_in_every_key() {
        for i in 0..12 {
            let mut signal = ChromaAccumulator::default();
            let pitch = |n: usize| (i + n) % 12;
            signal.roots[i] = 4.0;
            signal.roots[pitch(4)] = 26.0;
            signal.roots[pitch(7)] = 2.0;
            assert_eq!(signal.progression_support(1.0), [0.0; 12]);

            signal.bass[pitch(5)] = 1.0;
            signal.bass[pitch(7)] = 1.0;
            let vote = |s: &ChromaAccumulator| s.progression_support(1.0)[i];
            let mut note = [0.0; 12];
            note[i] = 0.5;
            signal.partial.add(note, 1.0);
            note.swap(i, pitch(7));
            signal.partial.add(note, 1.0);
            assert_eq!(vote(&signal), 0.0);
            note[i] = 0.5;
            signal.partial.add(note, 1.0);
            let maximum = vote(&signal);
            assert!((maximum - (0.5 / (0.5 + 0.16)) * 0.09375).abs() < 1e-14);
            // The evidence is relative to each distribution, independent
            // of level. Move mass from the fifth to the third.
            signal.bass = signal.bass.map(|x| 8.0 * x);
            signal.roots[pitch(7)] = 1.0;
            signal.roots[pitch(4)] = 27.0;
            assert_eq!(vote(&signal), maximum / 2.0);
            signal.roots[pitch(7)] = 0.0;
            assert_eq!(vote(&signal), 0.0);
            signal.roots[pitch(7)] = 4.0;
            signal.bass = [0.0; 12];
            signal.bass[pitch(1)] = 1.0;
            // Every fifth is built on this pitch. An unrelated bass
            // note a semitone away should not reverse that evidence.
            assert_eq!(vote(&signal), maximum);
            signal.bass = [0.0; 12];
            signal.bass[i] = 1.0;
            assert_eq!(vote(&signal), 0.0);
            // The same bass note without its own fifth loses support.
            signal.partial.fifths.swap(i, pitch(5));
            assert_eq!(vote(&signal), -maximum);
        }
    }

    #[test]
    fn a_concentrated_fifth_softens_both_signs_of_indirect_bass_evidence() {
        for i in 0..12 {
            let vote = |share: f64, offset: usize| {
                let mut signal = ChromaAccumulator {
                    roots: [1.0; 12],
                    ..Default::default()
                };
                for (root, weight) in [(i, share), ((i + 2) % 12, 1.0 - share)] {
                    let mut pair = [0.0; 12];
                    pair[root] = 0.5;
                    pair[(root + 7) % 12] = 0.5;
                    signal.partial.add(pair, weight);
                }
                // Match its own bass share to isolate the indirect vote.
                signal.bass[i] = share;
                signal.bass[(i + offset) % 12] = 0.0625;
                signal.bass[(i + 4) % 12] = 1.0 - share - 0.0625;
                signal.progression_support(1.0)[i]
            };
            for offset in [1, 5, 7] {
                let full = vote(1.0 / 12.0, offset);
                assert!(if offset == 1 { full < 0.0 } else { full > 0.0 });
                assert!((vote(0.0, offset) - full).abs() < 1e-14);
                assert!((vote(1.0 / 3.0, offset) - full / 2.0).abs() < 1e-14);
                assert!(vote(0.75, offset).abs() < 1e-14);
            }
        }
    }

    #[test]
    fn progression_fades_out_when_pitched_peaks_explain_too_little_power() {
        let vote = |coverage: f64| {
            let mut signal = ChromaAccumulator {
                roots: [1.0; 12],
                ..Default::default()
            };
            signal.bass[7] = 1.0;
            let mut pair = [0.0; 12];
            pair[0] = coverage / 2.0;
            pair[7] = coverage / 2.0;
            signal.partial.add(pair, 1.0);
            signal.progression_support(1.0)[0]
        };
        assert_eq!(vote(0.0), 0.0);
        assert_eq!(vote(0.375), 0.0);
        let full = vote(1.0);
        assert!(full > 0.0);
        assert!((vote(0.4375) - 0.5 * full).abs() < 1e-14);
        assert!((vote(0.5) - full).abs() < 1e-14);

        let mut window = [0.0; 12];
        window[..4].fill(0.125);
        let mut chords = PartialChords::default();
        chords.add(window, 7.0);
        assert_eq!(chords.progression_clarity(), 1.0);
        // Add an equally strong window with five pitch classes.
        window[3..5].fill(0.0625);
        chords.add(window, 1.0);
        assert_eq!(chords.progression_clarity(), 0.5);
        chords.add(window, 8.0);
        assert_eq!(chords.progression_clarity(), 0.0);
    }

    #[test]
    fn crowded_excerpts_limit_only_large_progression_votes_during_the_fade() {
        let mut signal = ChromaAccumulator {
            roots: [1.0; 12],
            ..Default::default()
        };
        signal.partial.cardinality[2] = 3.0;
        signal.partial.cardinality[5] = 1.0;
        signal.partial.pitched = 4.0;
        signal.partial.fifths[0] = 1.0;
        signal.partial.fifths[2] = 1.0;
        for bass in [0.0, 1.0] {
            signal.bass[0] = bass;
            signal.bass[2] = 1.0 - bass;
            let vote = |context| signal.progression_support(context)[0];
            let full = vote(1.0);
            assert!(if bass == 0.0 { full > 0.0 } else { full < 0.0 });
            assert_eq!(vote(0.25), 0.5 * full);
            assert!((vote(0.75) - 0.75 * full).abs() < 1e-14);
        }

        // A small difference between bass and pair share is below both caps.
        signal.bass[0] = 0.4375;
        signal.bass[2] = 0.5625;
        let full = signal.progression_support(1.0)[0];
        assert!(full > 0.0);
        assert_eq!(signal.progression_support(0.25)[0], full);
    }

    #[test]
    fn progression_support_fades_in_only_for_long_recordings() {
        let mut signal = ChromaAccumulator {
            roots: [1.0; 12],
            ending: [1.0; 12],
            ..Default::default()
        };
        signal.bass[5] = 1.0;
        let mut pair = [0.0; 12];
        pair[0] = 0.375;
        pair[7] = 0.375;
        signal.partial.add(pair, 1.0);
        let vote = |profile, seconds| {
            Evidence {
                signal: &signal,
                seconds,
                profile,
            }
            .tonic_support(&[1.0 / 12.0; 12])[0]
        };
        use KeyProfile::{Loop, Recording};
        assert_eq!(vote(Recording, 20.0), 0.0);
        let full = vote(Recording, 26.0);
        assert!(full > 0.0);
        assert_eq!(vote(Recording, 21.5), 0.5 * full);
        assert_eq!(vote(Recording, 23.0), 0.5_f64.sqrt() * full);
        assert_eq!(vote(Recording, 60.0), full);
        assert_eq!(vote(Loop, 60.0), vote(Loop, 6.0));
    }

    #[test]
    fn a_late_tonic_votes_gradually_and_only_for_recordings() {
        let mut chroma = [0.0; 12];
        chroma[0] = 0.5;
        chroma[2] = 0.25;
        chroma[7] = 0.25;
        let mut signal = ChromaAccumulator::default();
        let votes = |s: &ChromaAccumulator, seconds, profile| {
            Evidence {
                signal: s,
                seconds,
                profile,
            }
            .tonic_support(&chroma)
        };
        use KeyProfile::{Loop, Recording};
        assert_eq!(votes(&signal, 30.0, Recording), [0.0; 12]);
        signal.ending[7] = 1.0;
        assert_eq!(votes(&signal, 20.0, Recording), [0.0; 12]);
        assert_eq!(votes(&signal, 30.0, Loop), [0.0; 12]);
        let full = votes(&signal, 26.0, Recording);
        assert_eq!(full[7], 0.1);
        assert!(full[7] > full[0] && full[0] > full[2]);
        assert!(full[1] < 0.0);
        assert_eq!(votes(&signal, 23.0, Recording), full.map(|v| v / 2.0));
        signal.ending[7] = 16.0;
        assert_eq!(votes(&signal, 120.0, Recording), full);
    }

    #[test]
    fn loop_pairs_distinguish_a_root_from_its_fifth_at_low_coverage() {
        assert_eq!(PartialChords::default().loop_support(), [0.0; 12]);
        for i in 0..12 {
            let pitch = |n: usize| (i + n) % 12;
            let mut signal = PartialChords::default();
            let mut folded = [0.0; 12];
            folded[i] = tuning::PAIR_START / 2.0;
            folded[pitch(7)] = tuning::PAIR_START / 2.0;
            signal.add(folded, 2.0);
            let full = signal.loop_support();
            assert_eq!(full[i], tuning::PAIR_LIMIT);
            assert_eq!(full[pitch(7)], -tuning::PAIR_LIMIT);
            // Preserve the two endpoints and the half-strength midpoint
            // when the coverage range changes.
            let at = |coverage: f64| {
                let mut clearer = PartialChords::default();
                let mut peaks = [0.0; 12];
                peaks[i] = coverage / 2.0;
                peaks[pitch(7)] = coverage / 2.0;
                clearer.add(peaks, 1.0);
                clearer.loop_support()
            };
            let middle = (tuning::PAIR_START + tuning::PAIR_END) / 2.0;
            assert_eq!(at(middle), full.map(|x| 0.5 * x));
            assert_eq!(at(tuning::PAIR_END), [0.0; 12]);
        }
    }

    #[test]
    fn loop_tonics_combine_bass_and_triad_support_in_every_transposition() {
        for i in 0..12 {
            let mut signal = ChromaAccumulator::default();
            let pitch = |n: usize| (i + n) % 12;
            let votes = |s: &ChromaAccumulator| {
                Evidence {
                    signal: s,
                    seconds: 30.0,
                    profile: KeyProfile::Loop,
                }
                .tonic_support(&[0.0; 12])
            };
            signal.bass[i] = 1.0;
            signal.bass[pitch(7)] = 1.0;
            assert_eq!(votes(&signal), [0.0; 12]);
            // Equally frequent bass notes, only the first has a triad.
            signal.roots[i] = 1.0;
            signal.roots[pitch(7)] = 1.0;
            signal.roots[pitch(3)] = 1.0;
            let minor = votes(&signal);
            assert_eq!(minor[i], tuning::TONIC_LIMIT);
            assert!(minor[i] > minor[pitch(7)]);
            assert!(minor[pitch(3)] < 0.0);
            signal.roots.swap(pitch(3), pitch(4));
            signal.ending[pitch(7)] = 100.0;
            signal.bass = signal.bass.map(|x| x * 4.0);
            assert_eq!(votes(&signal), minor);
        }
    }

    #[test]
    fn a_resolution_requires_an_established_tonic_and_an_increase_near_the_end() {
        let mut c = [0.0; 12];
        c[0] = 0.5;
        c[7] = 0.25;
        c[9] = 0.125;
        c[11] = 0.125;
        let mut signal = ChromaAccumulator::default();
        signal.bass[0] = 1.0;
        signal.ending = c;
        let support = |s: &ChromaAccumulator, seconds, chroma: &[f64; 12]| {
            Evidence {
                signal: s,
                seconds,
                profile: KeyProfile::Recording,
            }
            .parallel_support(chroma, 0)
        };
        assert_eq!(support(&signal, 12.0, &c), 0.0);
        signal.ending[0] += 1.0;
        let major = support(&signal, 12.0, &c);
        assert!(major > 0.0);
        assert_eq!(support(&signal, 9.0, &c), major / 2.0);
        assert_eq!(support(&signal, 6.0, &c), 0.0);
        for notes in [&mut c, &mut signal.ending] {
            notes.swap(8, 9);
            notes.swap(10, 11);
        }
        assert_eq!(support(&signal, 12.0, &c), -major);
        signal.bass.swap(0, 7);
        assert_eq!(support(&signal, 12.0, &c), 0.0);
    }

    #[test]
    fn resolving_a_mixed_third_keeps_the_tonic_and_caps_confidence() {
        for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
            // Tonic, both thirds, fifth and flat seventh. Only the
            // proportion explained by resolved pitches changes.
            let mut chroma = [6., 0., 0., 1., 2., 0., 0., 4., 0., 0., 3., 0.];
            chroma.rotate_right(i);
            let chroma = chroma.map(|x| x / 16.0);
            let at = |coverage| {
                let mut signal = ChromaAccumulator {
                    roots: chroma.map(|x| x * x),
                    ..Default::default()
                };
                signal.bass[i] = 1.0;
                signal.partial.cardinality[5] = 1.0;
                signal.partial.pitched = coverage;
                let audio = Evidence {
                    signal: &signal,
                    seconds: 4.0,
                    profile: KeyProfile::Loop,
                };
                estimate_key(&chroma, Some(audio)).unwrap()
            };
            let (clear, original) = at(0.75);
            let (diffuse, adjusted) = at(0.25);
            assert_eq!(
                clear,
                Key {
                    tonic,
                    mode: Mode::Major
                }
            );
            assert_eq!(
                diffuse,
                Key {
                    tonic,
                    mode: Mode::Minor
                }
            );
            assert!(adjusted > 0.0 && adjusted <= original);
        }
    }

    #[test]
    fn mixed_thirds_alone_cannot_overrule_a_major_loop() {
        let mut signal = ChromaAccumulator::default();
        signal.bass[0] = 1.0;
        signal.partial.cardinality[3] = 1.0;
        let support = |s: &ChromaAccumulator, flat| {
            let mut c = [0.0; 12];
            c[0] = 0.5 - flat;
            c[3] = 0.0625;
            c[4] = 0.1875;
            c[7] = 0.25;
            c[10] = flat;
            Evidence {
                signal: s,
                seconds: 4.0,
                profile: KeyProfile::Loop,
            }
            .parallel_support(&c, 0)
        };
        signal.partial.pitched = tuning::MODE_START;
        assert_eq!(support(&signal, 0.0), 0.0);
        assert!(support(&signal, 0.1) < 0.0);
        signal.partial.pitched = tuning::MODE_END;
        assert_eq!(support(&signal, 0.1), 0.0);
    }

    #[test]
    fn bass_votes_are_bounded_and_require_a_shared_scale() {
        let mut signal = ChromaAccumulator::default();
        let chroma = |outside| {
            let mut bins = [0.0; 12];
            bins[0] = 0.5 - outside;
            bins[1] = outside;
            bins[4] = 0.25;
            bins[9] = 0.25;
            bins
        };
        assert_eq!(signal.loop_evidence(&chroma(0.0)), [0.0; 12]);
        signal.bass[0] = 1.0;
        let limit = tuning::RELATIVE_LIMIT;
        let width = 1.0 / tuning::SCALE_SLOPE;
        assert_eq!(signal.loop_evidence(&chroma(0.0))[0], limit);
        assert!((signal.loop_evidence(&chroma(width / 2.0))[0] - limit / 2.0).abs() < 1e-12);
        assert_eq!(signal.loop_evidence(&chroma(1.5 * width))[0], 0.0);
        signal.bass[9] = 1.0;
        assert_eq!(signal.loop_evidence(&chroma(0.0))[0], 0.0);
        signal.bass[0] = 0.0;
        assert_eq!(signal.loop_evidence(&chroma(0.0))[0], -limit);
    }

    #[test]
    fn supporting_bass_notes_require_both_a_full_scale_and_chords() {
        let mut signal = ChromaAccumulator::default();
        let mut scale = [0.0; 12];
        for i in [0, 2, 4, 5, 7, 9, 11] {
            scale[i] = 1.0 / 7.0;
        }
        signal.bass[0] = 1.0;
        signal.bass[9] = 1.0;
        signal.bass[7] = 1.0;
        signal.partial.cardinality[1] = 1.0;
        assert_eq!(signal.loop_evidence(&scale)[0], 0.0);
        signal.partial.cardinality[3] = 1.0;
        let vote = (tuning::CHORD_WEIGHT * tuning::RELATIVE_GAIN / 6.0).min(tuning::RELATIVE_LIMIT);
        assert!(vote > 0.0);
        assert!((signal.loop_evidence(&scale)[0] - vote).abs() < 1e-12);
        scale[0] += scale[11];
        scale[11] = 0.0;
        assert_eq!(signal.loop_evidence(&scale)[0], 0.0);
    }

    #[test]
    fn a_clear_third_disables_the_flat_seventh_correction() {
        let signal = ChromaAccumulator::default();
        let adjust = |third, amount, seventh| {
            let mut chroma = [0.0; 12];
            chroma[0] = 0.5;
            chroma[third] = amount;
            chroma[7] = 0.5 - amount - seventh;
            chroma[10] = seventh;
            let mut major = [0.0; 12];
            let mut minor = [0.0; 12];
            signal.refine_loop(&chroma, &mut major, &mut minor);
            assert_eq!(major[0], -minor[0]);
            minor[0]
        };
        for third in [3, 4] {
            assert_eq!(adjust(third, 0.0, 0.0), 0.0);
            let clear = tuning::THIRD_FLOOR;
            let seventh = tuning::SEVENTH_FLOOR;
            assert_eq!(adjust(third, 0.0, 2.0 * seventh), tuning::SEVENTH_LIMIT);
            assert_eq!(
                adjust(third, clear / 2.0, seventh / 2.0),
                tuning::SEVENTH_LIMIT / 4.0
            );
            assert_eq!(adjust(third, clear, 2.0 * seventh), 0.0);
        }
    }

    #[test]
    fn pair_correction_is_bounded_and_fades_without_changing_the_pair_mean() {
        let mut partial = PartialChords::default();
        for (notes, weight) in [(&[4, 7][..], 1.0), (&[0][..], 1.0)] {
            let mut folded = [0.0; 12];
            for &n in notes {
                folded[n] = 1.0 / notes.len() as f64;
            }
            partial.add(folded, weight);
        }
        let refine = |s| {
            let mut maj = [0.0; 12];
            let mut min = [0.0; 12];
            partial.refine(&mut maj, &mut min, s);
            for i in 0..12 {
                assert_eq!(maj[i], -min[(i + 9) % 12]);
                assert!(maj[i].abs() <= 0.15);
            }
            maj[0]
        };
        assert!(refine(6.0) > 0.0);
        assert_eq!(refine(4.0), refine(6.0));
        assert_eq!(refine(7.0), refine(6.0) / 2.0);
        assert_eq!(refine(8.0), 0.0);
        assert_eq!(refine(60.0), 0.0);
    }

    #[test]
    fn sparse_pitch_evidence_preserves_minor_tonic_support() {
        // Keep the relative strength of A–C fixed while varying what
        // fraction of the frame power the pitch picker could explain.
        let minor_adjustment = |coverage: f64, gain: f64| {
            let mut partial = PartialChords::default();
            for (notes, duration) in [(&[9, 0][..], 1.0), (&[5, 0][..], 2.0), (&[4][..], 3.0)] {
                let mut folded = [0.0; 12];
                for &n in notes {
                    folded[n] = coverage / notes.len() as f64;
                }
                partial.add(folded, gain * duration);
            }
            let mut maj = [0.0; 12];
            let mut min = [0.0; 12];
            partial.refine(&mut maj, &mut min, 5.0);
            min[9]
        };
        let sparse = minor_adjustment(0.5, 1.0);
        assert!(sparse > 0.0);
        assert!(sparse > minor_adjustment(1.0, 1.0));
        assert_eq!(sparse, minor_adjustment(0.5, 0.125));
    }

    #[test]
    fn a_fixed_number_of_voices_keeps_the_cadence_score_at_any_gain() {
        let mut partial = PartialChords::default();
        for (i, gain) in [(4, 1.0), (1, 0.25), (2, 0.125)] {
            let mut folded = [0.0; 12];
            folded[i] = 0.4;
            folded[i + 3] = 0.15;
            partial.add(folded, gain);
        }
        let mut maj = [0.72; 12];
        let mut min = [0.74; 12];
        partial.refine(&mut maj, &mut min, 4.0);
        assert_eq!(maj, [0.72; 12]);
        assert_eq!(min, [0.74; 12]);
    }
}
