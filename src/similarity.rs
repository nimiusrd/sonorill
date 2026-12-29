//! Compare track summaries without retaining samples, waveforms or beat lists.

use crate::texture::{BANDS, BINS};
use crate::{
    BAND_EDGES_HZ, Metrics, Mfcc, MfccCorrelations, PITCH_CLASSES, PitchContour, Report, SECTIONS,
    SILENCE_PEAK, Texture,
};
use std::collections::BTreeMap;

// Sixth-beat resolution covers both binary and triplet divisions.
const STEPS_PER_BEAT: usize = 6;
const INTERVAL_BINS: usize = 4 * STEPS_PER_BEAT;

/// Fixed-size summary for repeated comparisons, obtained from [Report::features].
///
/// Keep these in memory to run multiple searches without decoding again.
/// The representation is private and has no stable on-disk format.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackFeatures {
    duration: f64,
    sustain: f64,
    metrics: Metrics,
    change: Option<[f64; BANDS]>,
    modulation: Option<[f64; BANDS]>,
    onset: Option<[f64; BINS]>,
    // Cache transformations once per recording.
    ranked_change: [f64; BANDS],
    local: Option<LocalTimbre>,
    mfcc: Option<Mfcc>,
    mfcc_correlations: Option<MfccCorrelations>,
    pitch_contour: Option<PitchContour>,
    activity: f64,
    onset_strength: f64,
    bands: [f64; BAND_EDGES_HZ.len()],
    chroma: Option<[f64; PITCH_CLASSES.len()]>,
    bpm: Option<f64>,
    beat_count: usize,
    intervals: Option<[f64; INTERVAL_BINS]>,
}

impl Report {
    /// Skip tracks whose peak never exceeds −60 dBFS.
    pub fn features(&self) -> Option<TrackFeatures> {
        (self.peak > SILENCE_PEAK).then(|| {
            let chroma = self.tonality.chroma;
            let mut ranked_change = self.texture.spectral_change.unwrap_or_default();
            let activity = ranked_change.iter().sum();
            ranked_change.sort_unstable_by(f64::total_cmp);
            let onset_strength = self
                .texture
                .onset_correlation
                .as_ref()
                .map_or(0.0, |v| v.iter().map(|x| x.abs()).sum());
            TrackFeatures {
                duration: self.duration_seconds(),
                sustain: self.rms / f64::from(self.peak),
                metrics: self.metrics,
                change: self.texture.spectral_change,
                modulation: self.texture.spectral_modulation,
                onset: self.texture.onset_correlation,
                ranked_change,
                local: LocalTimbre::new(&self.texture),
                mfcc: self.texture.mfcc,
                mfcc_correlations: self.texture.mfcc_correlations,
                pitch_contour: self.texture.pitch_contour,
                activity,
                onset_strength,
                bands: self.spectrum.band_power,
                chroma: chroma.iter().any(|&p| p > 0.0).then_some(chroma),
                bpm: self.rhythm.bpm,
                beat_count: self.rhythm.beat_frames.len(),
                intervals: self.beat_intervals(),
            }
        })
    }

    // Express gaps between observed beats in units of the estimated period.
    // Split each vote across adjacent bins to tolerate small timing errors.
    // Long rests share the final bin. No beat list is needed after this step.
    fn beat_intervals(&self) -> Option<[f64; INTERVAL_BINS]> {
        let bpm = self.rhythm.bpm?;
        let beats = &self.rhythm.beat_frames;
        if beats.len() < 2 {
            return None;
        }
        let scale = bpm * STEPS_PER_BEAT as f64 / (60.0 * f64::from(self.sample_rate));
        let mut bins = [0.0; INTERVAL_BINS];
        for pair in beats.windows(2) {
            let gap = pair[1].checked_sub(pair[0])? as f64 * scale;
            let position = gap.min((INTERVAL_BINS - 1) as f64);
            let i = position as usize;
            bins[i] += 1.0 - position.fract();
            if i + 1 < INTERVAL_BINS {
                bins[i + 1] += position.fract();
            }
        }
        Some(bins.map(|x| x / (beats.len() - 1) as f64))
    }
}

/// Relative importance of each similarity component. Set a weight to zero to omit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimilarityWeights {
    /// Spectral balance, change and cepstral statistics (default 35).
    pub timbre: u16,
    /// Pitch-class overlap and ordered changes (default 15).
    pub harmony: u16,
    /// BPM proximity (default 10).
    pub tempo: u16,
    /// Onset timing, pulse, density and relative beat intervals (default 10).
    pub rhythm: u16,
    /// Intensity (default 10).
    pub energy: u16,
    /// Level evolution and complexity (default 20).
    pub structure: u16,
}

impl SimilarityWeights {
    /// Start here to select only specific components.
    pub const ZERO: Self = Self {
        timbre: 0,
        harmony: 0,
        tempo: 0,
        rhythm: 0,
        energy: 0,
        structure: 0,
    };

    /// General-purpose balance used by [Default].
    pub const BALANCED: Self = Self {
        timbre: 35,
        harmony: 15,
        tempo: 10,
        rhythm: 10,
        energy: 10,
        structure: 20,
    };

    /// Find another performance in a similar key and at a similar tempo.
    pub const PERFORMANCE: Self = Self {
        timbre: 5,
        harmony: 40,
        tempo: 40,
        rhythm: 5,
        energy: 5,
        structure: 5,
    };

    /// Find another arrangement of a work. Emphasize pitch content and
    /// the order of sections, allowing for changes in instrumentation and tempo.
    pub const ARRANGEMENT: Self = Self {
        timbre: 5,
        harmony: 40,
        tempo: 5,
        rhythm: 10,
        energy: 5,
        structure: 35,
    };

    /// Emphasize spectral changes and balance across pieces, ignoring tempo.
    pub const SOUND: Self = Self {
        timbre: 75,
        harmony: 10,
        tempo: 0,
        rhythm: 5,
        energy: 5,
        structure: 5,
    };

    /// Find other music by instrumentation, rhythmic feel and dynamics,
    /// using tempo as a weak cue. Ignore key and absolute level.
    /// Artist and album metadata never enter the comparison.
    pub const DISCOVERY: Self = Self {
        timbre: 60,
        tempo: 5,
        rhythm: 15,
        structure: 20,
        ..Self::ZERO
    };

    /// Compare level contours and rhythmic feel across pieces without absolute pitch classes.
    pub const STYLE: Self = Self {
        timbre: 10,
        harmony: 0,
        tempo: 10,
        rhythm: 35,
        energy: 5,
        structure: 40,
    };

    /// Match excerpts of the same recording. Put more weight on tempo when
    /// the query contains at least 16 detected beats. Resolve this once for
    /// the query so all candidates use the same weights.
    pub const fn for_segment(query: &TrackFeatures) -> Self {
        if query.beat_count < 16 {
            Self {
                timbre: 30,
                harmony: 45,
                tempo: 5,
                rhythm: 5,
                energy: 10,
                structure: 5,
            }
        } else {
            Self {
                timbre: 20,
                harmony: 35,
                tempo: 30,
                rhythm: 5,
                energy: 10,
                structure: 0,
            }
        }
    }
}

impl Default for SimilarityWeights {
    fn default() -> Self {
        Self::BALANCED
    }
}

/// Scores range from 0 to 1. Larger values indicate a closer match.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    /// Weighted mean over the available components.
    pub score: f64,
    /// Spectral changes, band overlap, brightness, bass and MFCCs. Includes
    /// local spectral contrast for excerpts of much longer recordings
    /// and band modulation and cepstral correlations for longer tracks.
    pub timbre: f64,
    /// Pitch-class overlap, if both tracks have chroma. Strongly aligned
    /// changes in longer recordings can partially compensate for a transposition.
    pub harmony: Option<f64>,
    /// Closeness on a log scale, if both tracks have BPM.
    pub tempo: Option<f64>,
    /// Onset correlation, pulse regularity, density and relative beat intervals when available.
    pub rhythm: f64,
    /// Overall intensity.
    pub energy: f64,
    /// Level contour, dynamics, contrast and complexity. Contour order fades
    /// out when the shorter recording spans fewer than two sections of the longer.
    pub structure: f64,
}

fn distance<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum()
}

// For unit-sum distributions this equals the sum of the pairwise minima.
fn overlap<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    (1.0 - 0.5 * distance(a, b)).max(0.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BandProfile {
    values: [f64; BANDS],
    squared_norm: f64,
}

impl BandProfile {
    fn new(values: [f64; BANDS]) -> Self {
        let squared_norm = values.iter().map(|x| x * x).sum();
        Self {
            values,
            squared_norm,
        }
    }

    // Tanimoto distance for non-negative profiles. Squaring differences
    // keeps small variations from dominating the existing timbre score
    // when only some candidates are long enough for this comparison.
    // Floor the combined energy to limit the effect of very quiet bands.
    fn distance(&self, other: &Self, floor: f64) -> f64 {
        let squared_distance = self
            .values
            .iter()
            .zip(&other.values)
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>();
        let energy = self.squared_norm + other.squared_norm;
        (2.0 * squared_distance / (energy.max(floor * floor) + squared_distance)).min(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LocalTimbre {
    edges: BandProfile,
    imbalance: BandProfile,
}

impl LocalTimbre {
    fn new(texture: &Texture) -> Option<Self> {
        let edge = texture.spectral_edges?;
        let motion = texture.spectral_change?;
        // A peak can cross a band boundary as the notes change. Smooth
        // the contrast over a third-octave on either side, extending the
        // endpoints so a flat profile stays flat.
        let smoothed = std::array::from_fn(|i| {
            0.25 * (edge[i.saturating_sub(1)] + 2.0 * edge[i] + edge[(i + 1).min(BANDS - 1)])
        });
        // Measure how unevenly the spectrum changes over time vs.
        // across frequency. This ratio is less sensitive to a particular
        // note dominating a band. Suppress nearly empty bands.
        let imbalance = std::array::from_fn(|i| {
            (motion[i] - smoothed[i]).abs() / (motion[i] + smoothed[i] + 0.005)
        });
        Some(Self {
            edges: BandProfile::new(smoothed),
            imbalance: BandProfile::new(imbalance),
        })
    }
}

// Full weight for one section of the longer recording, fading to zero
// over the next. Return zero if both durations are zero.
fn excerpt_weight(seconds: f64, longer: f64) -> f64 {
    let span = SECTIONS as f64 * seconds;
    if span < 2.0 * longer {
        (2.0 - span / longer).min(1.0)
    } else {
        0.0
    }
}

// Compare rises and falls independently of how much the mix compresses
// the level range. Weight by the smaller level range at the call site.
fn level_agreement(a: &Metrics, b: &Metrics) -> Option<f64> {
    let x = a.level_contour;
    let y = b.level_contour;
    let mx = x.iter().sum::<f64>() / SECTIONS as f64;
    let my = y.iter().sum::<f64>() / SECTIONS as f64;
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (u, v) in x.iter().zip(y) {
        let (p, q) = (u - mx, v - my);
        xx += p * p;
        xy += p * q;
        yy += q * q;
    }
    (xx.min(yy) > f64::EPSILON).then(|| (xy / (xx * yy).sqrt()).clamp(0.0, 1.0))
}

impl TrackFeatures {
    fn harmony(&self, other: &Self, ordered: f64) -> Option<f64> {
        let (a, b) = (self.chroma.as_ref()?, other.chroma.as_ref()?);
        let global = overlap(a, b);
        let (Some(x), Some(y)) = (&self.pitch_contour, &other.pitch_contour) else {
            return Some(global);
        };
        if ordered == 0.0 {
            return Some(global);
        }
        // Strong common motion supports the overlap. Square the correlation
        // to damp chance excursions and never add more than the overlap or
        // the headroom. Limit the penalty for unrelated movement so a short
        // candidate cannot win just because it lacks an ordered comparison.
        let combine = |base: f64, agreement: f64| {
            let shared = agreement.powi(2);
            let gain = base.min(1.0 - base) * shared / (0.25 + 0.75 * shared);
            let penalty = base * (1.0 - shared) / 16.0;
            base + ordered * (gain - penalty)
        };
        let direct = combine(global, x.similarity(y));
        let mut best = direct;
        // Require one consistent pitch shift across all sections. Even
        // perfect alignment can recover only half the gap to a direct hit.
        for (shift, agreement) in x.transpositions(y) {
            // Sum in the same order after swapping the recordings.
            let mut differences: [f64; PITCH_CLASSES.len()] =
                std::array::from_fn(|i| (a[i] - b[(i + shift) % b.len()]).abs());
            differences.sort_unstable_by(f64::total_cmp);
            let shifted = (1.0 - 0.5 * differences.iter().sum::<f64>()).max(0.0);
            let gain = combine(shifted, agreement) - direct;
            best = best.max(direct + ordered * (agreement - 0.5) * gain);
        }
        Some(best)
    }

    fn structure(&self, other: &Self, excerpt: f64, ordered: f64, drift: f64) -> f64 {
        let (a, b) = (&self.metrics, &other.metrics);
        let contrast = (a.contrast - b.contrast).abs();
        let complexity = (a.complexity - b.complexity).abs();
        let contour = distance(&a.level_contour, &b.level_contour) / SECTIONS as f64;
        let mut shape = contour + excerpt * (0.5 * (contrast + complexity) - contour);
        let evidence = ordered * (8.0 * a.contrast.min(b.contrast)).min(1.0);
        if evidence > 0.0 {
            if let Some(agreement) = level_agreement(a, b) {
                // Half the support from aligned levels is independent of
                // duration. The rest fades with drift in units of sections.
                let aligned = agreement * (0.5 + 0.5 / (1.0 + drift * drift));
                let penalty = (1.0 - shape) * (1.0 - aligned) / 8.0;
                shape += evidence * (penalty - shape * aligned);
            }
        }
        1.0 - 0.6 * shape
            - 0.15 * (a.dynamics - b.dynamics).abs()
            - 0.15 * contrast
            - 0.1 * complexity
    }

    fn spectral_balance(&self, other: &Self, seconds: f64, longer: f64) -> f64 {
        let (a, b) = (&self.metrics, &other.metrics);
        let balance = 0.6 * overlap(&self.bands, &other.bands)
            + 0.25 * (1.0 - (a.brightness - b.brightness).abs())
            + 0.15 * (1.0 - (a.bass - b.bass).abs());
        let timbre = match (&self.change, &other.change) {
            (Some(x), Some(y)) => {
                // Compare where the spectrum moves and, more weakly, how
                // concentrated that movement is regardless of register.
                let motion = 0.75 * distance(x, y)
                    + 0.25 * distance(&self.ranked_change, &other.ranked_change);
                let activity = self.activity + other.activity;
                // Normalize active recordings by their combined motion. Keep
                // small changes in sustained tones from amplifying noise.
                let change = (1.0 - motion / activity.max(0.5)).max(0.0);
                balance + 0.75 * (5.0 * activity).min(1.0) * (change - balance)
            }
            _ => balance,
        };
        // Use full strength from 4 to 8 seconds with linear fades.
        // Require the longer track to provide context for at least
        // the middle of that range, even when the clip is briefer.
        let short = (seconds / 2.0 - 1.0)
            .min(2.0 - seconds / 8.0)
            .clamp(0.0, 1.0);
        let weight = excerpt_weight(seconds.max(6.0), longer) * short;
        if weight == 0.0 {
            return timbre;
        }
        if let (Some(x), Some(y)) = (&self.local, &other.local) {
            let edges = 1.0 - x.edges.distance(&y.edges, 0.01);
            let imbalance = 1.0 - x.imbalance.distance(&y.imbalance, 1.0);
            timbre + weight * (0.125 * (edges - timbre) + 0.25 * (imbalance - timbre))
        } else {
            timbre
        }
    }

    // Compare relative changes in each band. Intermittent high-frequency
    // sounds can distinguish mixes even when the bass dominates.
    fn modulation_similarity(&self, other: &Self) -> Option<f64> {
        let left = self.modulation.as_ref()?;
        let right = other.modulation.as_ref()?;
        let error: f64 = left.iter().zip(right).map(|(l, r)| (l - r).powi(2)).sum();
        Some((1.0 + 4.0 * (error / left.len() as f64).sqrt()).recip())
    }

    fn timbre(&self, other: &Self, shorter: f64, longer: f64, context: f64) -> f64 {
        let spectral = self.spectral_balance(other, shorter, longer);
        let (Some(x), Some(y)) = (&self.mfcc, &other.mfcc) else {
            return spectral;
        };
        // A short excerpt can cover just one sound. Let the envelope
        // discount a spectral match, with no reliance on joint motion.
        let brief = || spectral * (0.875 + 0.125 * x.similarity(y));
        if context == 0.0 {
            return brief();
        }
        let (Some(a), Some(b)) = (&self.mfcc_correlations, &other.mfcc_correlations) else {
            return brief();
        };
        let full = 0.125 * spectral + 0.5 * x.envelope_similarity(y) + 0.375 * a.similarity(b);
        // One intermittent band must not overrule the spectrum
        // and envelope. Limit the change in timbre to 3/128.
        let full = match self.modulation_similarity(other) {
            Some(modulation) => full + 0.375 * (modulation - full).clamp(-0.0625, 0.0625),
            None => full,
        };
        if context == 1.0 {
            return full;
        }
        let short = brief();
        short + context * (full - short)
    }

    /// Rank `candidate` for this query using [SimilarityWeights::DISCOVERY].
    ///
    /// For queries longer than a minute, reduce the score of candidates
    /// shorter than a minute by up to 0.04. For queries under two minutes,
    /// close tempos or similar band modulation can soften the penalty when
    /// both tempos are available. Near two minutes, a strong mismatch
    /// in rhythm or band modulation limits this relief. For queries over
    /// 105 seconds, clips shorter than 29 seconds can lose more of their
    /// score within the same 0.04 limit when band motion differs. A close
    /// rhythm match protects a clip from that extra penalty.
    ///
    /// Past two minutes, a dynamic clip ending quietly can recover some
    /// or all of the extra motion penalty. Very brief clips can lose
    /// more when the query has a high RMS-to-peak ratio or their band
    /// powers differ. A close match in band motion helps once a clip
    /// spans more than one of the query's 16 sections. Fragments shorter
    /// than both 12 seconds and one section get less credit for coverage.
    /// For clips under 48 seconds, a high score can also be discounted
    /// when both MFCC envelopes are available and differ substantially.
    /// This check starts when the query exceeds two minutes plus 1.5
    /// times the clip length. Strongly matching band motion or a fade
    /// backed by tempo and rhythm can soften this discount. All of these
    /// adjustments require band modulation on both tracks and spare close
    /// rhythm matches. The strongest discount applies within the 0.04 limit.
    ///
    /// For a query over two minutes and a candidate over one minute,
    /// similar timbre and RMS-to-peak ratios can raise the score by up
    /// to 0.04 if both mean spectral change and band modulation agree.
    /// The boost fades in over the next eight and four seconds respectively
    /// and can close at most a quarter of the gap to a perfect score.
    /// Missing change or modulation measurements disable this timbre boost.
    ///
    /// Two tracks over two minutes and less than one second apart in
    /// length can also match as alternate versions. This requires close
    /// tempos, similar beat coverage and structure, and agreement in both
    /// the centered chroma profiles and the changes in section levels.
    /// The larger boost wins. Version evidence can add up to 0.12 and
    /// close at most three quarters of the gap to 1.0. Missing tempo,
    /// sparse beats or a flat pitch or level profile disable this boost.
    ///
    /// The result is directional. Score all candidates before taking the
    /// best matches. [Self::similarity] and [find_similar] remain symmetric
    /// in their pairwise scores and do not apply this adjustment.
    ///
    /// ```
    /// use sonorill::TrackFeatures;
    /// use std::collections::BTreeMap;
    ///
    /// fn suggestions(tracks: &BTreeMap<u32, TrackFeatures>, source: u32) -> Vec<(u32, f64)> {
    ///     let Some(query) = tracks.get(&source) else { return Vec::new() };
    ///     let mut hits: Vec<_> = tracks.iter()
    ///         .filter(|(id, _)| **id != source)
    ///         .filter_map(|(&id, candidate)| Some((id, query.discovery_score(candidate)?)))
    ///         .collect();
    ///     // A stable sort keeps ascending IDs on ties.
    ///     hits.sort_by(|a, b| b.1.total_cmp(&a.1));
    ///     hits.truncate(5);
    ///     hits
    /// }
    /// ```
    pub fn discovery_score(&self, candidate: &Self) -> Option<f64> {
        let comparison = self.similarity(candidate, SimilarityWeights::DISCOVERY)?;
        if candidate.duration >= MINUTE {
            let sound = self.long_track_bonus(candidate, &comparison);
            let version = self.version_bonus(candidate, &comparison);
            return Some(comparison.score + sound.max(version));
        }
        if self.duration <= MINUTE {
            return Some(comparison.score);
        }
        let motion = self.modulation_similarity(candidate);
        let penalty = duration_penalty(&comparison, self.duration, candidate.duration, motion);
        let adjusted = self.long_query_penalty(candidate, &comparison, motion, penalty);
        Some((comparison.score - adjusted).max(0.0))
    }

    // Treat matching editions as independent evidence. A different mix can
    // change the spectrum and the RMS-to-peak ratio without changing the piece.
    fn version_bonus(&self, other: &Self, comparison: &Similarity) -> f64 {
        let shorter = self.duration.min(other.duration);
        let gap = (self.duration - other.duration).abs();
        if shorter <= 2.0 * MINUTE || gap >= 1.0 || comparison.structure <= 0.875 {
            return 0.0;
        }
        let Some(tempo) = comparison.tempo else {
            return 0.0;
        };
        let (Some(a), Some(b)) = (&self.chroma, &other.chroma) else {
            return 0.0;
        };
        // A small tempo discrepancy matters more over a long performance.
        // Also compare how much of each recording the detected beats cover.
        let left = self.beat_seconds();
        let right = other.beat_seconds();
        let coverage = (left / self.duration).min(right / other.duration);
        let drift = (2.0 * gap)
            .max(shorter * (1.0 - tempo))
            .max(0.5 * (left - right).abs());
        if drift >= 2.0 || coverage <= 0.5 {
            return 0.0;
        }

        // Remove the uniform chroma component. Compare signed changes
        // between consecutive sections, so a shared loud baseline cannot win.
        let mean_a = a.iter().sum::<f64>() / a.len() as f64;
        let mean_b = b.iter().sum::<f64>() / b.len() as f64;
        let pitch = profile_agreement(a.iter().zip(b).map(|(x, y)| (x - mean_a, y - mean_b)));
        let movement = profile_agreement(
            self.metrics
                .level_contour
                .windows(2)
                .zip(other.metrics.level_contour.windows(2))
                .map(|(x, y)| (x[1] - x[0], y[1] - y[0])),
        );
        let pattern = ((pitch * movement - 0.375) / 0.125).clamp(0.0, 1.0);
        let structure = ((comparison.structure - 0.875) / 0.0625).min(1.0);
        let span = ((shorter - 2.0 * MINUTE) / 2.0).min(1.0);
        let timing = (2.0 - drift).min(1.0) * ((coverage - 0.5) * 4.0).min(1.0);
        let headroom = MAX_VERSION_BONUS.min(0.75 * (1.0 - comparison.score));
        headroom * span * timing * structure * pattern
    }

    fn beat_seconds(&self) -> f64 {
        self.bpm
            .map_or(0.0, |bpm| self.beat_count as f64 * 60.0 / bpm)
    }

    // Compare two kinds of motion in the same bands. The mean absolute
    // change can be alike even when intermittent attacks differ greatly.
    fn long_track_bonus(&self, candidate: &Self, comparison: &Similarity) -> f64 {
        if self.duration <= 2.0 * MINUTE
            || candidate.duration <= MINUTE
            || comparison.timbre <= 0.75
        {
            return 0.0;
        }
        // RMS relative to peak is unchanged by a uniform gain adjustment.
        let gap = (self.sustain - candidate.sustain).abs();
        if !gap.is_finite() || gap >= 0.10 {
            return 0.0;
        }
        let (Some(left), Some(right)) = (&self.change, &candidate.change) else {
            return 0.0;
        };
        let Some(motion) = self.modulation_similarity(candidate).filter(|m| *m > 0.50) else {
            return 0.0;
        };
        let modulation = ((motion - 0.50) * 4.0).min(1.0);
        // Keep near-empty bands from dominating the relative difference.
        let distance: f64 = left
            .iter()
            .zip(right)
            .map(|(a, b)| (a - b).abs() / (a.abs() + b.abs() + 0.005))
            .sum();
        let change = (2.0 - 12.0 * (distance / left.len() as f64)).clamp(0.0, 1.0);
        let sustain = 1.0 - (10.0 * gap).powi(2);
        let timbre = ((comparison.timbre - 0.75) * 8.0).min(1.0);
        let support = sustain * timbre * (modulation * change).sqrt();

        // Fade in on both duration boundaries. Preserve the separation of near-perfect matches.
        let span =
            long_query_weight(self.duration) * ((candidate.duration - MINUTE) / 4.0).min(1.0);
        let headroom = MAX_DURATION_ADJUSTMENT.min(0.25 * (1.0 - comparison.score));
        headroom * span * support
    }

    fn long_query_penalty(
        &self,
        candidate: &Self,
        comparison: &Similarity,
        motion: Option<f64>,
        penalty: f64,
    ) -> f64 {
        let Some(motion) = motion else {
            return penalty;
        };
        let query = self.duration;
        let duration = candidate.duration;
        let pulse_gap = rhythm_gap(comparison.rhythm);
        if query <= 2.0 * MINUTE || pulse_gap == 0.0 {
            return penalty;
        }

        // Count how many query sections the candidate could cover.
        // Introduce the adjustment gradually after the two-minute mark.
        let sections = SECTIONS as f64 * duration / query;
        let phase = long_query_weight(query);
        // Fade the short-coverage penalty over 12–24 seconds or
        // one to two query sections, whichever interval is longer.
        let length = duration / 12.0;
        let brief = (2.0 - sections.min(length)).clamp(0.0, 1.0).powi(2);
        // A fragment can move up when other short clips move down.
        // Release this safeguard as it approaches 12 s or one section.
        let fragment = ((1.0 - sections.max(length)) / 0.25).clamp(0.0, 1.0);
        // Give band motion more weight as the clip spans 1–1.5 query
        // sections. Require a stronger match to discount an envelope gap.
        let motion = motion_match(motion);
        let aligned = motion * ((sections - 1.0) / 0.5).clamp(0.0, 1.0);
        let mismatch = self.envelope_mismatch(candidate, comparison, motion * aligned);
        let extra = fragment.max(mismatch);
        let basic = base_penalty(duration);
        if brief == 0.0 && penalty <= basic && extra == 0.0 {
            return penalty;
        }

        let sustain = ((self.sustain - 0.175) / 0.075).clamp(0.0, 1.0);
        let gap = 0.5 * distance(&self.bands, &candidate.bands);
        let band_gap = ((gap - 0.25) / 0.10).clamp(0.0, 1.0);
        let risk = sustain.max(band_gap);

        // The decay at the end of a brief performance can dominate its
        // band motion. Only refund the extra motion penalty, never the base.
        let mut adjusted = penalty;
        if penalty > basic {
            let coverage = ((sections - 0.75) / 0.5).clamp(0.0, 1.0);
            let support =
                self.fade_support(candidate) * coverage * (2.0 - 4.0 * risk).clamp(0.0, 1.0);
            adjusted -= (penalty - basic) * phase * support;
        }

        // Taper the short-coverage adjustment over 30–60 seconds.
        let taper = 1.0 - (duration / 30.0 - 1.0).max(0.0).powi(2);
        let weight = phase * brief * taper * (1.0 - aligned) * risk * pulse_gap;
        // Spend the remaining budget once, even if several cues agree.
        let weight = weight.max(phase * pulse_gap * extra);
        adjusted + (MAX_DURATION_ADJUSTMENT - adjusted) * weight
    }

    // Short excerpts get a light MFCC weight in timbre(). Cross-check
    // high scores against the envelope when the query is much longer.
    fn envelope_mismatch(
        &self,
        candidate: &Self,
        comparison: &Similarity,
        motion_support: f64,
    ) -> f64 {
        let duration = candidate.duration;
        let margin = self.duration - 2.0 * MINUTE - 1.5 * duration;
        let seconds_per_section = duration / SECTIONS as f64;
        if seconds_per_section >= 3.0 || margin <= 0.0 || comparison.score <= 0.75 {
            return 0.0;
        }
        let (Some(x), Some(y)) = (&self.mfcc, &candidate.mfcc) else {
            return 0.0;
        };
        let gap = ((0.625 - x.envelope_similarity(y)) / 0.125).clamp(0.0, 1.0);
        let high = ((comparison.score - 0.75) / 0.05).min(1.0);
        let short = (3.0 - seconds_per_section).min(1.0);

        // As the regular timbre comparison gains context (2 s per
        // section), release this check. A fade needs both a close tempo
        // and compatible rhythm to support a different envelope.
        let pace = comparison.tempo.map_or(0.0, tempo_match);
        let rhythm = ((comparison.rhythm - 0.65) / 0.05).clamp(0.0, 1.0);
        let fade = (2.0 * self.fade_support(candidate)).min(1.0);
        let support = motion_support.max(pace * rhythm * fade);
        (margin / 30.0).min(1.0) * short * gap * high * (1.0 - support)
    }

    fn fade_support(&self, candidate: &Self) -> f64 {
        let contrast = ((self.metrics.contrast - 0.70) / 0.10).clamp(0.0, 1.0);
        let tail = ((0.05 - candidate.metrics.level_contour[SECTIONS - 1]) / 0.04).clamp(0.0, 1.0);
        let dynamics =
            ((self.metrics.dynamics.min(candidate.metrics.dynamics) - 0.25) / 0.10).clamp(0.0, 1.0);
        let bass =
            ((0.125 - (self.metrics.bass - candidate.metrics.bass).abs()) / 0.05).clamp(0.0, 1.0);
        contrast * tail * dynamics * bass
    }

    /// Compare two tracks. Returns None if every weighted component is unavailable
    /// or all weights are zero. Missing tempo or chroma never counts as agreement.
    pub fn similarity(&self, other: &Self, weights: SimilarityWeights) -> Option<Similarity> {
        let (a, b) = (&self.metrics, &other.metrics);
        let shorter = self.duration.min(other.duration);
        let longer = self.duration.max(other.duration);
        // Fade in longer-term evidence from two to four seconds per section.
        let excerpt = excerpt_weight(shorter, longer);
        let ordered = (shorter / (2 * SECTIONS) as f64 - 1.0).clamp(0.0, 1.0) * (1.0 - excerpt);
        let timbre = self.timbre(other, shorter, longer, ordered);
        let harmony = self.harmony(other, ordered);
        let tempo = self
            .bpm
            .zip(other.bpm)
            .map(|(x, y)| (1.0 - (x.log2() - y.log2()).abs()).max(0.0));
        let pulse = 1.0 - 0.7 * (a.rhythm - b.rhythm).abs() - 0.3 * (a.density - b.density).abs();
        let rhythm = match (&self.intervals, &other.intervals) {
            (Some(x), Some(y)) => 0.6 * overlap(x, y) + 0.4 * pulse,
            _ => pulse,
        };
        let rhythm = match (&self.onset, &other.onset) {
            (Some(x), Some(y)) => {
                // Use absolute mass because centered correlations can be
                // negative. Weak periodicity must not magnify a small change.
                let mass = self.onset_strength + other.onset_strength;
                let timing = (1.0 - distance(x, y) / mass.max(1.0)).max(0.0);
                // Let conflicting attacks lower the beat-based score without
                // counting the same mismatch twice or overriding a missed beat.
                rhythm - 0.75 * (rhythm - timing).max(0.0)
            }
            _ => rhythm,
        };
        let energy = 1.0 - (a.energy - b.energy).abs();
        let drift = if ordered > 0.0 {
            SECTIONS as f64 * (1.0 - shorter / longer)
        } else {
            0.0
        };
        let structure = self.structure(other, excerpt, ordered, drift);

        let mut total = 0.0;
        let mut sum = 0.0;
        for (weight, component) in [
            (weights.timbre, Some(timbre)),
            (weights.harmony, harmony),
            (weights.tempo, tempo),
            (weights.rhythm, Some(rhythm)),
            (weights.energy, Some(energy)),
            (weights.structure, Some(structure)),
        ] {
            if let Some(value) = component {
                sum += f64::from(weight) * value;
                total += f64::from(weight);
            }
        }
        if total == 0.0 {
            return None;
        }
        Some(Similarity {
            score: (sum / total).clamp(0.0, 1.0),
            timbre,
            harmony,
            tempo,
            rhythm,
            energy,
            structure,
        })
    }
}

const MINUTE: f64 = 60.0;
const MAX_DURATION_ADJUSTMENT: f64 = 0.04;
const MAX_VERSION_BONUS: f64 = 0.12;

// Twice the dot product divided by the combined energy. The floor keeps
// tiny fluctuations around a constant profile from looking like a match.
fn profile_agreement(pairs: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (mut dot, mut power) = (0.0, 0.0);
    for (x, y) in pairs {
        dot += x * y;
        power += x * x + y * y;
    }
    (2.0 * dot / power.max(1.0 / 128.0)).clamp(0.0, 1.0)
}

fn long_query_weight(seconds: f64) -> f64 {
    ((seconds - 2.0 * MINUTE) / 8.0).clamp(0.0, 1.0)
}

fn base_penalty(candidate_seconds: f64) -> f64 {
    MAX_DURATION_ADJUSTMENT * (1.0 - candidate_seconds / MINUTE)
}

fn rhythm_gap(rhythm: f64) -> f64 {
    ((0.90 - rhythm) / 0.025).clamp(0.0, 1.0)
}

fn tempo_match(tempo: f64) -> f64 {
    (2.0 - 24.0 * (1.0 - tempo)).clamp(0.0, 1.0)
}

fn motion_match(motion: f64) -> f64 {
    ((motion - 0.70) / 0.05).clamp(0.0, 1.0)
}

fn duration_penalty(
    comparison: &Similarity,
    query_seconds: f64,
    candidate_seconds: f64,
    motion: Option<f64>,
) -> f64 {
    const CLIP_LIMIT: f64 = 29.0;
    const LATE_QUERY: f64 = 105.0;

    let minute_query = query_seconds < 2.0 * MINUTE;
    let check_clip = query_seconds > LATE_QUERY && candidate_seconds < CLIP_LIMIT;

    let mut penalty = base_penalty(candidate_seconds);
    if minute_query {
        penalty = minute_penalty(
            comparison,
            query_seconds,
            candidate_seconds,
            motion,
            penalty,
        );
    }
    // A short clip may still outrank a full track after all relief is gone.
    // Use only the unused part of the same 0.04 budget. Keep this check
    // past two minutes to avoid a discontinuity at the boundary.
    if let Some(motion) = motion.filter(|_| check_clip) {
        let late = ((query_seconds - LATE_QUERY) / 5.0).min(1.0);
        let brief = 1.0
            - ((candidate_seconds - 25.0) / (CLIP_LIMIT - 25.0))
                .max(0.0)
                .powi(2);
        let weight = late * brief * clip_mismatch(comparison, motion);
        penalty += (MAX_DURATION_ADJUSTMENT - penalty) * weight;
    }
    penalty
}

fn clip_mismatch(comparison: &Similarity, motion: f64) -> f64 {
    // Strong agreement in structure can explain some difference in band
    // motion. For milder differences, require a rhythm mismatch as well.
    let structure_gap = 0.90 - comparison.structure;
    let strong = 0.55 - motion + structure_gap.min(0.0);
    let joint = (0.60 - motion)
        .min(0.65 - comparison.rhythm)
        .min(structure_gap);
    // A very similar pulse protects even clips with different dynamics.
    (strong.max(joint) / 0.05)
        .clamp(0.0, 1.0)
        .min(rhythm_gap(comparison.rhythm))
}

fn minute_penalty(
    comparison: &Similarity,
    query_seconds: f64,
    candidate_seconds: f64,
    modulation: Option<f64>,
    penalty: f64,
) -> f64 {
    const CLIP_SECONDS: f64 = 15.0;
    // Keep scores for candidates >= 30 s unchanged. Lowering those can
    // promote even shorter clips. Taper the extra correction over 29–30 s.
    let late = ((query_seconds - 100.0) / 5.0).clamp(0.0, 1.0);
    let brief = 1.0 - (candidate_seconds - 29.0).clamp(0.0, 1.0).powi(2);
    let weight = late * brief;
    // Use the larger disagreement once. Missing motion is not a mismatch.
    let rhythm_gap = (0.60 - comparison.rhythm) / 0.05;
    let motion_gap = modulation.map_or(0.0, |v| 0.60 - v);
    let retained = |motion_range: f64| {
        let mismatch = rhythm_gap.max(motion_gap / motion_range).clamp(0.0, 1.0);
        1.0 - weight * mismatch
    };

    // Retain some of the duration-only relief (at most 1/8) for moderate
    // motion differences. Demand closer agreement for the extra relief.
    let base_relief = candidate_seconds.min(CLIP_SECONDS * retained(0.15)) / (2.0 * MINUTE);
    let (relief, fade_seconds) = if let Some(tempo) = comparison.tempo {
        // Use the stronger of close tempi and similar band modulation.
        // Never count both as independent evidence.
        let pace = tempo_match(tempo);
        let motion = modulation.map_or(0.0, motion_match);
        // Fade this evidence in between 15 and 30 seconds.
        let span = (candidate_seconds / CLIP_SECONDS - 1.0).clamp(0.0, 1.0);
        let ratio = candidate_seconds / MINUTE;
        let evidence = ratio.min(0.5) * (1.0 + 2.0 * span * pace.max(motion));
        // Preserve longer candidates when both cues are weak. Always
        // retain at least a fifth of the ramped penalty.
        let supported = ratio * ratio.max(evidence);
        // Fade out over the full five seconds for clips up to 20 s,
        // even with a known tempo. By 25 s, the fade lasts two seconds.
        let fade = 5.0 - 3.0 * ((candidate_seconds - 20.0) / 5.0).clamp(0.0, 1.0);
        ((supported.min(0.8) * retained(0.05)).max(base_relief), fade)
    } else {
        (base_relief, 5.0)
    };

    // Ramp up from 60 to 72 s. Reach the full penalty at two minutes.
    let ramp = ((query_seconds - MINUTE) / 12.0).min(1.0);
    let fade = ((2.0 * MINUTE - query_seconds) / fade_seconds).min(1.0);
    penalty * ramp * (1.0 - relief * fade)
}

/// A search hit, borrowing its identifier from the collection.
#[derive(Debug, PartialEq)]
pub struct Match<'a, K> {
    /// Candidate identifier in the collection supplied to the search.
    pub id: &'a K,
    /// Direct comparison with the query. Reranking can change the position
    /// of a hit without changing this score or its component values.
    pub similarity: Similarity,
}

/// Return at most `limit` other tracks, best score first, breaking ties by ascending ID.
/// An unknown query or a query with no comparable candidates returns an empty list.
/// To exclude alternate recordings of the same work, use [find_similar_by_work].
/// To discourage redundant results after the first hit, use [find_diverse].
/// To favor tracks with other close matches in common, use [find_neighbors].
/// To downrank short clips in a mixed-duration catalog, use [TrackFeatures::discovery_score].
///
/// ```
/// use sonorill::{Analyzer, find_similar, SimilarityWeights};
/// use std::collections::BTreeMap;
///
/// let mut tracks = BTreeMap::new();
/// for (id, amplitude) in [(1, 0.5), (2, 0.25), (3, 0.0)] {
///     let mut analyzer = Analyzer::new(8000, 1)?;
///     analyzer.process(&[amplitude, -amplitude].repeat(4000))?;
///     if let Some(features) = analyzer.finish()?.features() {
///         tracks.insert(id, features);
///     }
/// }
/// let hits = find_similar(&tracks, &1, 5, SimilarityWeights::default());
/// assert_eq!(hits.len(), 1);
/// assert_eq!(*hits[0].id, 2);
/// # Ok::<(), sonorill::Error>(())
/// ```
pub fn find_similar<'a, K: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
) -> Vec<Match<'a, K>> {
    best_matches(track_matches(tracks, query, limit, weights), limit)
}

fn track_matches<'a, K: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
) -> Vec<Match<'a, K>> {
    let Some(seed) = tracks.get(query).filter(|_| limit > 0) else {
        return Vec::new();
    };
    tracks
        .iter()
        .filter(|(id, _)| *id != query)
        .filter_map(|(id, track)| {
            Some(Match {
                id,
                similarity: seed.similarity(track, weights)?,
            })
        })
        .collect()
}

/// Find other works when several tracks may represent the same piece.
///
/// `work_id` maps each track ID to its work, using your library's metadata.
/// All versions of the query work are excluded. Each other work contributes
/// its highest-scoring recording, breaking ties by ascending track ID.
/// Apply `limit` after grouping. Without work IDs, use [find_similar].
///
/// ```
/// use sonorill::{find_similar_by_work, Analyzer, SimilarityWeights};
/// use std::collections::BTreeMap;
///
/// let mut analyzer = Analyzer::new(8000, 1)?;
/// analyzer.process(&[0.25, -0.25].repeat(4000))?;
/// let features = analyzer.finish()?.features().unwrap();
/// // Equal scores make the first recording ID of each work win.
/// let catalog = BTreeMap::from([
///     (("A", 1), features), (("A", 2), features),
///     (("B", 1), features), (("B", 2), features),
/// ]);
/// let hits = find_similar_by_work(
///     &catalog, &("A", 1), 5, SimilarityWeights::SOUND, |id| id.0,
/// );
/// assert_eq!(hits.len(), 1);
/// assert_eq!(*hits[0].id, ("B", 1));
/// # Ok::<(), sonorill::Error>(())
/// ```
pub fn find_similar_by_work<'a, K: Ord, W: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
    work_id: impl Fn(&'a K) -> W,
) -> Vec<Match<'a, K>> {
    best_matches(work_matches(tracks, query, limit, weights, work_id), limit)
}

fn work_matches<'a, K: Ord, W: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
    work_id: impl Fn(&'a K) -> W,
) -> Vec<Match<'a, K>> {
    let Some((key, seed)) = tracks.get_key_value(query).filter(|_| limit > 0) else {
        return Vec::new();
    };
    let source = work_id(key);
    let mut best = BTreeMap::new();
    for (id, track) in tracks {
        if id == key {
            continue;
        }
        let work = work_id(id);
        if work == source {
            continue;
        }
        let Some(similarity) = seed.similarity(track, weights) else {
            continue;
        };
        // BTreeMap visits the lowest track ID first. Keep it on ties.
        let hit = best.entry(work).or_insert(Match { id, similarity });
        if similarity.score > hit.similarity.score {
            *hit = Match { id, similarity };
        }
    }
    best.into_values().collect()
}

/// Favor candidates that share close neighbors with the query.
///
/// Take the first 48 results of [find_similar]. For each candidate, compare
/// its four closest peers in this set with the query's four closest peers,
/// excluding the candidate itself from both lists. For each shared peer,
/// divide the candidate's one-based rank plus one by three. Sort by that
/// value, retaining the original order on ties. Unavailable comparisons
/// cannot supply a peer. Results beyond the first 48 keep their order.
///
/// Even the first hit can change. Scores still describe the original pair
/// and need not decrease. Apply any catalog filters before searching.
/// Changing only `limit` takes a prefix of the same ranking. At most 48 × 47
/// additional comparisons are needed, regardless of the catalog size.
pub fn find_neighbors<'a, K: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
) -> Vec<Match<'a, K>> {
    let hits = track_matches(tracks, query, limit, weights);
    neighborhood_matches(tracks, hits, limit, weights)
}

/// As in [find_neighbors], first excluding the query work and taking only
/// each work's closest recording, as in [find_similar_by_work].
pub fn find_neighbors_by_work<'a, K: Ord, W: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
    work_id: impl Fn(&'a K) -> W,
) -> Vec<Match<'a, K>> {
    let hits = work_matches(tracks, query, limit, weights, work_id);
    neighborhood_matches(tracks, hits, limit, weights)
}

fn neighborhood_matches<'a, K: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    hits: Vec<Match<'a, K>>,
    limit: usize,
    weights: SimilarityWeights,
) -> Vec<Match<'a, K>> {
    const WINDOW: usize = 48;
    const PEERS: usize = 4;
    let mut hits = best_matches(hits, limit.max(WINDOW));
    let count = hits.len().min(WINDOW);
    if count > PEERS + 1 {
        let window: Vec<_> = hits[..count]
            .iter()
            .map(|h| (h.id, &tracks[h.id]))
            .collect();
        let mut priority = BTreeMap::new();
        for (index, &(id, seed)) in window.iter().enumerate() {
            let peers = window.iter().filter(|&&(other, _)| other != id);
            let candidates = peers.clone().filter_map(|&(other, track)| {
                Some(Match {
                    id: other,
                    similarity: seed.similarity(track, weights)?,
                })
            });
            let closest = best_matches(candidates.collect(), PEERS);
            let shared = peers
                .take(PEERS)
                .filter(|&&(other, _)| closest.iter().any(|m| m.id == other))
                .count();
            // Multiply by the common denominator to compare exact integer
            // priorities. Stable sorting preserves the direct order on ties.
            priority.insert(id, (index + 2) * 3_usize.pow((PEERS - shared) as u32));
        }
        hits[..count].sort_by_key(|hit| priority[hit.id]);
    }
    hits.truncate(limit);
    hits
}

/// Prefer a varied shortlist while keeping the first hit from [find_similar].
///
/// Each subsequent pick maximizes its query score minus one quarter of its
/// highest similarity to a previous pick. All comparisons use `weights`.
/// Missing comparisons impose no penalty. Ties prefer the smaller ID.
/// Scores describe the original query and can increase between picks.
///
/// This uses linear scratch space and up to `limit` passes over the candidates.
/// Use a small limit for large collections. See [find_diverse_by_work] to
/// exclude other versions of the same work.
pub fn find_diverse<'a, K: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
) -> Vec<Match<'a, K>> {
    let hits = track_matches(tracks, query, limit, weights);
    diverse_matches(tracks, hits, limit, weights)
}

/// Select as in [find_diverse] after grouping as in [find_similar_by_work].
/// Only each work's closest recording to the query competes for a place.
/// All versions of the query work are excluded before the first pick.
pub fn find_diverse_by_work<'a, K: Ord, W: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    query: &K,
    limit: usize,
    weights: SimilarityWeights,
    work_id: impl Fn(&'a K) -> W,
) -> Vec<Match<'a, K>> {
    let hits = work_matches(tracks, query, limit, weights, work_id);
    diverse_matches(tracks, hits, limit, weights)
}

fn diverse_matches<'a, K: Ord>(
    tracks: &'a BTreeMap<K, TrackFeatures>,
    hits: Vec<Match<'a, K>>,
    limit: usize,
    weights: SimilarityWeights,
) -> Vec<Match<'a, K>> {
    let count = limit.min(hits.len());
    let mut selected = Vec::with_capacity(count);
    // Store just the strongest overlap with any pick. One new comparison
    // per remaining track per step avoids a quadratic table of scores.
    let mut remaining: Vec<_> = hits
        .into_iter()
        .map(|hit| (&tracks[hit.id], hit, 0.0_f64))
        .collect();
    while selected.len() < count {
        let (index, _, _) = remaining
            .iter()
            .enumerate()
            .map(|(i, (_, hit, overlap))| (i, hit.id, hit.similarity.score - 0.25 * overlap))
            .max_by(|a, b| a.2.total_cmp(&b.2).then_with(|| b.1.cmp(a.1)))
            .expect("at least one candidate remains");
        let (anchor, hit, _) = remaining.swap_remove(index);
        selected.push(hit);
        if selected.len() < count {
            for (track, _, overlap) in &mut remaining {
                if let Some(pair) = anchor.similarity(track, weights) {
                    *overlap = overlap.max(pair.score);
                }
            }
        }
    }
    selected
}

fn best_matches<K: Ord>(mut hits: Vec<Match<'_, K>>, limit: usize) -> Vec<Match<'_, K>> {
    let compare = |a: &Match<K>, b: &Match<K>| {
        b.similarity
            .score
            .total_cmp(&a.similarity.score)
            .then_with(|| a.id.cmp(b.id))
    };
    if limit < hits.len() {
        hits.select_nth_unstable_by(limit, compare);
        hits.truncate(limit);
    }
    hits.sort_unstable_by(compare);
    hits
}
