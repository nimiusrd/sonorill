//! Compare track summaries without retaining samples, waveforms or beat lists.

use crate::{BAND_EDGES_HZ, Metrics, PITCH_CLASSES, Report, SECTIONS, SILENCE_PEAK};
use std::collections::BTreeMap;

/// Fixed-size summary for repeated comparisons, obtained from [Report::features].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackFeatures {
    metrics: Metrics,
    bands: [f64; BAND_EDGES_HZ.len()],
    chroma: Option<[f64; PITCH_CLASSES.len()]>,
    bpm: Option<f64>,
}

impl Report {
    /// Skip tracks whose peak never exceeds −60 dBFS.
    pub fn features(&self) -> Option<TrackFeatures> {
        let chroma = self.tonality.chroma;
        (self.peak > SILENCE_PEAK).then_some(TrackFeatures {
            metrics: self.metrics,
            bands: self.spectrum.band_power,
            chroma: chroma.iter().any(|&p| p > 0.0).then_some(chroma),
            bpm: self.rhythm.bpm,
        })
    }
}

/// Relative importance of each similarity component. Set a weight to zero to omit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimilarityWeights {
    /// Spectral balance (default 30).
    pub timbre: u16,
    /// Pitch-class overlap (default 20).
    pub harmony: u16,
    /// BPM proximity (default 15).
    pub tempo: u16,
    /// Pulse and density (default 10).
    pub rhythm: u16,
    /// Intensity (default 10).
    pub energy: u16,
    /// Level evolution and complexity (default 15).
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
}

impl Default for SimilarityWeights {
    fn default() -> Self {
        Self {
            timbre: 30,
            harmony: 20,
            tempo: 15,
            rhythm: 10,
            energy: 10,
            structure: 15,
        }
    }
}

/// Scores range from 0 to 1. Larger values indicate a closer match.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    /// Weighted mean over the available components.
    pub score: f64,
    /// Spectral band overlap, brightness and bass.
    pub timbre: f64,
    /// Absolute pitch-class overlap, if both tracks have chroma.
    pub harmony: Option<f64>,
    /// Closeness on a log scale, if both tracks have BPM.
    pub tempo: Option<f64>,
    /// Pulse regularity and density.
    pub rhythm: f64,
    /// Overall intensity.
    pub energy: f64,
    /// Level contour, dynamics, contrast and complexity.
    pub structure: f64,
}

fn distance<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum()
}

// For unit-sum distributions this equals the sum of the pairwise minima.
fn overlap<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    (1.0 - 0.5 * distance(a, b)).max(0.0)
}

impl TrackFeatures {
    /// Compare two tracks. Returns None if every weighted component is unavailable
    /// or all weights are zero. Missing tempo or chroma never counts as agreement.
    pub fn similarity(&self, other: &Self, weights: SimilarityWeights) -> Option<Similarity> {
        let (a, b) = (&self.metrics, &other.metrics);
        let timbre = 0.6 * overlap(&self.bands, &other.bands)
            + 0.25 * (1.0 - (a.brightness - b.brightness).abs())
            + 0.15 * (1.0 - (a.bass - b.bass).abs());
        let harmony = self
            .chroma
            .as_ref()
            .zip(other.chroma.as_ref())
            .map(|(x, y)| overlap(x, y));
        let tempo = self
            .bpm
            .zip(other.bpm)
            .map(|(x, y)| (1.0 - (x.log2() - y.log2()).abs()).max(0.0));
        let rhythm = 1.0 - 0.7 * (a.rhythm - b.rhythm).abs() - 0.3 * (a.density - b.density).abs();
        let energy = 1.0 - (a.energy - b.energy).abs();
        let contour = distance(&a.level_contour, &b.level_contour) / SECTIONS as f64;
        let structure = 1.0
            - 0.6 * contour
            - 0.15 * (a.dynamics - b.dynamics).abs()
            - 0.15 * (a.contrast - b.contrast).abs()
            - 0.1 * (a.complexity - b.complexity).abs();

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

/// A search hit, borrowing its identifier from the collection.
#[derive(Debug, PartialEq)]
pub struct Match<'a, K> {
    pub id: &'a K,
    pub similarity: Similarity,
}

/// Return at most `limit` other tracks, best score first, breaking ties by ascending ID.
/// An unknown query or a query with no comparable candidates returns an empty list.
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
    let Some(seed) = tracks.get(query).filter(|_| limit > 0) else {
        return Vec::new();
    };
    let mut hits: Vec<_> = tracks
        .iter()
        .filter(|(id, _)| *id != query)
        .filter_map(|(id, track)| {
            Some(Match {
                id,
                similarity: seed.similarity(track, weights)?,
            })
        })
        .collect();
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
