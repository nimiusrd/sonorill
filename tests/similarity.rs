use sonorill::{
    Analyzer, Metrics, Report, SECTIONS, SimilarityWeights, TrackFeatures, find_similar,
};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

fn analyze(samples: &[f32]) -> Report {
    let mut analyzer = Analyzer::new(8000, 1).unwrap();
    analyzer.process(samples).unwrap();
    analyzer.finish().unwrap()
}

fn tone(hz: f64) -> Vec<f32> {
    (0..8000)
        .map(|i| (TAU * hz * f64::from(i) / 8000.0).cos() as f32)
        .collect()
}

fn pulse(hz: f64, bpm: usize) -> Vec<f32> {
    let mut period = vec![0.0; 480_000 / bpm];
    period[..1200].copy_from_slice(&tone(hz)[..1200]);
    period.repeat(10)
}

fn features(samples: &[f32]) -> TrackFeatures {
    analyze(samples).features().unwrap()
}

#[test]
fn silent_streams_have_no_search_features() {
    for amplitude in [0.0, -0.001] {
        let report = analyze(&[amplitude; 8001]);
        assert_eq!(report.metrics, Metrics::default());
        assert!(report.features().is_none());
    }
}

#[test]
fn metrics_remain_bounded_for_short_loud_and_partial_blocks() {
    for samples in [
        vec![f32::MAX],
        vec![0.5; 801],
        tone(440.0),
        pulse(110.0, 160),
    ] {
        let report = analyze(&samples);
        let m = report.metrics;
        for value in [
            m.energy,
            m.brightness,
            m.bass,
            m.density,
            m.rhythm,
            m.dynamics,
            m.complexity,
            m.contrast,
        ]
        .into_iter()
        .chain(m.level_contour)
        {
            assert!((0.0..=1.0).contains(&value), "{m:?}");
        }
        assert!(m.level_contour.contains(&1.0));
        let f = report.features().unwrap();
        assert_eq!(
            f.similarity(&f, SimilarityWeights::default())
                .unwrap()
                .score,
            1.0
        );
    }
    assert_eq!(analyze(&[0.5; 801]).metrics.level_contour, [1.0; SECTIONS]);
}

#[test]
fn metrics_distinguish_spectral_spread_pitch_diversity_and_steady_beats() {
    let bass = analyze(&tone(110.0)).metrics;
    let treble = analyze(&tone(3000.0)).metrics;
    assert!(bass.bass > 0.99 && treble.bass < 0.01);
    assert!(treble.brightness > bass.brightness + 0.5);
    let mut chord = tone(110.0);
    for component in [tone(330.0), tone(523.25)] {
        for (x, y) in chord.iter_mut().zip(component) {
            *x += y;
        }
    }
    let rich = analyze(&chord).metrics;
    assert!(rich.complexity > bass.complexity + 0.2);
    assert!(rich.density > bass.density + 0.2);
    let slow = analyze(&pulse(110.0, 80)).metrics;
    let fast = analyze(&pulse(110.0, 160)).metrics;
    assert!(fast.rhythm > 0.7 && bass.rhythm == 0.0);
    assert!(fast.energy > slow.energy && fast.density > slow.density);
}

#[test]
fn level_contour_preserves_order_and_weights_partial_blocks_by_duration() {
    assert_eq!(analyze(&[0.5; 25_123]).metrics.dynamics, 0.0);
    let mut samples = vec![0.25; 8000];
    samples.extend([1.0; 8000]);
    let up = analyze(&samples);
    let m = up.metrics;
    assert_eq!(m.level_contour[..8], [0.25; 8]);
    assert_eq!(m.level_contour[8..], [1.0; 8]);
    assert_eq!(m.contrast, 0.75);
    assert!((m.dynamics - 0.75).abs() < 1e-12);
    samples.reverse();
    let down = features(&samples);
    let up = up.features().unwrap();
    let weights = SimilarityWeights {
        structure: 1,
        ..SimilarityWeights::ZERO
    };
    assert!(up.similarity(&down, weights).unwrap().score < 0.6);

    let mut tail = vec![0.0; 800];
    tail.extend([1.0; 200]);
    let m = analyze(&tail).metrics;
    // The 13th section spans frames 750..812.5, of which the last fifth is loud.
    assert!((m.level_contour[12] - 0.2_f64.sqrt()).abs() < 1e-12);
    assert!((m.dynamics - 0.8).abs() < 1e-12);
}

#[test]
fn gain_and_stream_chunking_preserve_comparisons() {
    let samples = pulse(220.0, 120);
    let original = features(&samples);
    let stereo: Vec<_> = samples.iter().flat_map(|s| [s * 0.25, -s * 0.25]).collect();
    let mut analyzer = Analyzer::new(8000, 2).unwrap();
    for chunk in stereo.chunks(133) {
        analyzer.process(chunk).unwrap();
    }
    let other = analyzer.finish().unwrap().features().unwrap();
    let weights = SimilarityWeights::default();
    let comparison = original.similarity(&other, weights).unwrap();
    assert_eq!(Some(comparison), other.similarity(&original, weights));
    assert!(comparison.score > 0.99999, "{comparison:?}");
}

#[test]
fn only_available_components_contribute() {
    let short = features(&[0.5]);
    let music = features(&pulse(220.0, 120));
    let mut weights = SimilarityWeights {
        tempo: u16::MAX,
        harmony: u16::MAX,
        ..SimilarityWeights::ZERO
    };
    assert!(short.similarity(&music, weights).is_none());
    assert!(music.similarity(&music, SimilarityWeights::ZERO).is_none());
    weights.timbre = 1;
    let s = short.similarity(&music, weights).unwrap();
    assert!(s.harmony.is_none() && s.tempo.is_none());
    assert_eq!(s.score, s.timbre);
    let tracks = BTreeMap::from([(1, music), (2, short)]);
    weights.timbre = 0;
    assert!(find_similar(&tracks, &1, 5, weights).is_empty());
}

#[test]
fn weights_change_the_ranking_and_preserve_the_component_scores() {
    let tracks = BTreeMap::from([
        ("query", features(&pulse(220.0, 120))),
        ("pitch", features(&pulse(220.0, 80))),
        ("tempo", features(&pulse(1960.0, 120))),
    ]);
    let default = find_similar(&tracks, &"query", 10, SimilarityWeights::default());
    assert_eq!(*default[0].id, "pitch");
    assert_eq!(*default[1].id, "tempo");
    assert!(default[0].similarity.harmony.unwrap() > default[1].similarity.harmony.unwrap());
    let weights = SimilarityWeights {
        tempo: 1,
        ..SimilarityWeights::ZERO
    };
    let by_tempo = find_similar(&tracks, &"query", 1, weights);
    assert_eq!(by_tempo.len(), 1);
    assert_eq!(*by_tempo[0].id, "tempo");
    assert_eq!(by_tempo[0].similarity.score, 1.0);
    assert_eq!(by_tempo[0].similarity.timbre, default[1].similarity.timbre);
}

#[test]
fn ties_are_broken_by_id_before_truncation_and_query_is_excluded() {
    let track = features(&tone(440.0));
    let tracks = BTreeMap::from([(4, track), (2, track), (3, track), (1, track)]);
    let weights = SimilarityWeights::default();
    let hits = find_similar(&tracks, &2, 2, weights);
    assert_eq!(hits.iter().map(|hit| *hit.id).collect::<Vec<_>>(), [1, 3]);
    assert!(find_similar(&tracks, &2, 0, weights).is_empty());
    assert!(find_similar(&tracks, &5, 5, weights).is_empty());
}

#[test]
fn profiles_prioritize_different_matches_without_changing_component_scores() {
    let mut report = analyze(&pulse(220.0, 120));
    // Isolate tempo, chroma and beat spacing while holding the other
    // descriptors fixed. The second excerpt plays at a different speed.
    let mut track = |bpm, pitch, step, count| {
        report.tonality.chroma = [0.0; 12];
        report.tonality.chroma[pitch] = 1.0;
        report.rhythm.bpm = Some(bpm);
        report.rhythm.beat_frames = (0..count).map(|i| i * step).collect();
        report.features().unwrap()
    };
    let tracks = BTreeMap::from([
        ("query", track(120.0, 9, 4_000_u64, 8_u64)),
        ("slower", track(96.0, 9, 5_000, 8)),
        ("transposed", track(120.0, 2, 4_000, 8)),
        ("rests", track(120.0, 9, 8_000, 4)),
    ]);
    assert_eq!(SimilarityWeights::default(), SimilarityWeights::BALANCED);
    for (weights, expected) in [
        (SimilarityWeights::PERFORMANCE, "rests"),
        (SimilarityWeights::STYLE, "transposed"),
        (SimilarityWeights::for_segment(&tracks["query"]), "slower"),
    ] {
        let hits = find_similar(&tracks, &"query", 3, weights);
        assert_eq!(*hits[0].id, expected, "{hits:?}");
        for hit in hits {
            let rhythm = if *hit.id == "rests" { 0.4 } else { 1.0 };
            assert!((hit.similarity.rhythm - rhythm).abs() < 1e-12);
            assert!((0.0..=1.0).contains(&hit.similarity.score));
            assert_eq!(
                tracks[hit.id].similarity(&tracks["query"], weights),
                Some(hit.similarity)
            );
        }
    }
}

#[test]
fn excerpt_weights_depend_on_the_query_beat_count() {
    let mut report = analyze(&pulse(220.0, 120));
    for (count, tempo) in [(0, 5), (15, 5), (16, 30), (24, 30)] {
        report.rhythm.beat_frames = (0..count).map(|i| i * 4_000).collect();
        let weights = SimilarityWeights::for_segment(&report.features().unwrap());
        assert_eq!(weights.tempo, tempo);
        assert_eq!(
            weights.timbre
                + weights.harmony
                + weights.tempo
                + weights.rhythm
                + weights.energy
                + weights.structure,
            100
        );
    }
}

#[test]
fn relative_beat_intervals_are_continuous_at_bin_edges_and_bound_long_rests() {
    let mut report = analyze(&pulse(220.0, 120));
    let mut with_gap = |gap: u64| {
        report.rhythm.beat_frames = vec![0, 4_000, 4_000 + gap, 8_000 + gap];
        report.features().unwrap()
    };
    let seed = with_gap(4_000);
    let compare = |other| {
        seed.similarity(&other, SimilarityWeights::STYLE)
            .unwrap()
            .rhythm
    };
    assert!(compare(with_gap(4_001)) > 0.999);
    assert!(compare(with_gap(8_000)) < 0.9);
    assert_eq!(compare(with_gap(16_000)), compare(with_gap(24_000)));
}
