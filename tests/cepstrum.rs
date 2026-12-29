use sonorill::{Analyzer, MFCC_COUNT, Mfcc, MfccCorrelations};
use std::f32::consts::TAU;

#[test]
fn imported_summaries_reject_invalid_stats_and_compare_extremes_symmetrically() {
    let zeros = [0.0; MFCC_COUNT];
    let mut invalid = zeros;
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        invalid[MFCC_COUNT - 1] = x;
        assert!(Mfcc::from_stats(invalid, zeros).is_none());
        assert!(Mfcc::from_stats(zeros, invalid).is_none());
    }
    invalid[0] = -1.0;
    invalid[MFCC_COUNT - 1] = 0.0;
    assert!(Mfcc::from_stats(zeros, invalid).is_none());
    let a = Mfcc::from_stats([f32::MAX; MFCC_COUNT], zeros).unwrap();
    let b = Mfcc::from_stats([f32::MIN; MFCC_COUNT], [f32::MAX; MFCC_COUNT]).unwrap();
    assert_eq!(a.similarity(&a), 1.0);
    assert_eq!(a.similarity(&b), b.similarity(&a));
    assert!((0.0..1.0).contains(&a.similarity(&b)));
}

#[test]
fn imported_correlations_check_length_and_signed_range() {
    for value in [-127, 0, 127] {
        let values = [value; 51];
        let restored = MfccCorrelations::from_values(&values).unwrap();
        assert_eq!(restored.values(), values);
    }
    assert!(MfccCorrelations::from_values(&[0; 50]).is_none());
    assert!(MfccCorrelations::from_values(&[0; 52]).is_none());
    let mut invalid = [0; 51];
    invalid[50] = i8::MIN;
    assert!(MfccCorrelations::from_values(&invalid).is_none());
}

#[test]
fn cepstrum_survives_gain_polarity_and_incomplete_stereo_frames() {
    let rate = 44_100;
    let input: Vec<_> = (0..rate)
        .map(|i| {
            let hz = if i < rate / 2 { 330.0 } else { 220.0 };
            (TAU * hz * i as f32 / rate as f32).sin()
        })
        .collect();
    let mut mono = Analyzer::new(rate, 1).unwrap();
    mono.process(&input).unwrap();
    let mono = mono.finish().unwrap().texture;
    let a = mono.mfcc.unwrap();
    let mut stereo = Analyzer::new(rate, 2).unwrap();
    let scaled: Vec<_> = input.iter().flat_map(|x| [x / 8.0, -x / 8.0]).collect();
    for chunk in scaled.chunks(511) {
        stereo.process(chunk).unwrap();
    }
    let stereo = stereo.finish().unwrap().texture;
    let left = mono.spectral_modulation.unwrap();
    let right = stereo.spectral_modulation.unwrap();
    assert!(left.iter().zip(right).all(|(x, y)| (x - y).abs() < 1e-10));
    let b = stereo.mfcc.unwrap();
    let correlations = mono.mfcc_correlations.unwrap();
    assert_eq!(correlations, stereo.mfcc_correlations.unwrap());
    assert_eq!(
        MfccCorrelations::from_values(correlations.values()),
        Some(correlations)
    );
    assert!(correlations.values().iter().any(|&value| value != 0));
    assert!(a.std_dev().iter().any(|&v| v > 1.0));
    assert!(a.similarity(&b) > 1.0 - 1e-12);
    assert_eq!(Mfcc::from_stats(*a.mean(), *a.std_dev()), Some(a));
}

#[test]
fn only_comparable_long_tracks_use_joint_motion_to_break_a_tie() {
    use sonorill::{SimilarityWeights, find_similar};
    use std::collections::BTreeMap;

    let rate = 44_100;
    let measure = |second| {
        let signal: Vec<_> = (0..rate)
            .map(|i| {
                let hz = if i < rate / 2 { 220.0 } else { second };
                (TAU * hz * i as f32 / rate as f32).sin()
            })
            .collect();
        let mut analyzer = Analyzer::new(rate, 1).unwrap();
        analyzer.process(&signal).unwrap();
        analyzer.finish().unwrap()
    };
    let mut report = measure(330.0);
    // Isolate the original cepstral blend when modulation is unavailable.
    report.texture.spectral_modulation = None;
    let a = report.texture.mfcc_correlations.unwrap();
    let b = measure(1760.0).texture.mfcc_correlations.unwrap();
    assert!(a.similarity(&b) < 1.0);
    assert_eq!(a.similarity(&b), b.similarity(&a));
    // Vary only the duration and the correlations. The marginal means,
    // spreads and all other similarity components are identical.
    let mut track = |seconds, correlations| {
        report.frames = u64::from(rate) * seconds;
        report.texture.mfcc_correlations = correlations;
        report.features().unwrap()
    };
    let weights = SimilarityWeights {
        timbre: 1,
        ..SimilarityWeights::ZERO
    };
    let seed = track(64, Some(a));
    let other = track(64, Some(b));
    assert_eq!(other, track(64, MfccCorrelations::from_values(b.values())));
    let timbre = |candidate| seed.similarity(&candidate, weights).unwrap().timbre;
    let full = timbre(other);
    assert!((full - (0.625 + 0.375 * a.similarity(&b))).abs() < 1e-12);
    assert_eq!(full, other.similarity(&seed, weights).unwrap().timbre);
    assert_eq!(timbre(track(64, None)), 1.0);
    assert_eq!(timbre(track(32, Some(b))), 1.0);
    assert!((timbre(track(48, Some(b))) - (1.0 + full) / 2.0).abs() < 1e-12);
    assert_eq!(timbre(track(1024, Some(b))), 1.0);
    let library = BTreeMap::from([(0, seed), (1, other), (2, seed)]);
    let hits = find_similar(&library, &0, 2, weights);
    assert_eq!(*hits[0].id, 2);
    assert_eq!(hits[0].similarity.score, 1.0);
}

#[test]
fn mfcc_breaks_a_spectral_tie_without_penalizing_unavailable_statistics() {
    use sonorill::{SimilarityWeights, find_similar};
    use std::collections::BTreeMap;

    let mut audio = Analyzer::new(44_100, 1).unwrap();
    audio
        .process(&[0.25, -0.125, -0.5, 0.125].repeat(8192))
        .unwrap();
    let mut report = audio.finish().unwrap();
    let original = report.features().unwrap();
    let source = report.texture.mfcc.unwrap();
    report.texture.mfcc = Mfcc::from_stats(*source.mean(), [50.0; MFCC_COUNT]);
    let different = report.features().unwrap();
    let catalog = BTreeMap::from([(0, original), (1, different), (2, original)]);
    let weights = SimilarityWeights::SOUND;
    let hits = find_similar(&catalog, &0, 2, weights);
    assert_eq!(*hits[0].id, 2);
    assert_eq!(hits[0].similarity.timbre, 1.0);
    assert!((0.875..1.0).contains(&hits[1].similarity.timbre));

    report.texture.mfcc = None;
    let unavailable = report.features().unwrap();
    assert_eq!(
        original.similarity(&unavailable, weights).unwrap().timbre,
        1.0
    );
    assert_eq!(
        different.similarity(&unavailable, weights).unwrap().timbre,
        1.0
    );
}
