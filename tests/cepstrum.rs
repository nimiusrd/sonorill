use sonorill::{Analyzer, MFCC_COUNT, Mfcc};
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
    let a = mono.finish().unwrap().texture.mfcc.unwrap();
    let mut stereo = Analyzer::new(rate, 2).unwrap();
    let scaled: Vec<_> = input.iter().flat_map(|x| [x / 8.0, -x / 8.0]).collect();
    for chunk in scaled.chunks(511) {
        stereo.process(chunk).unwrap();
    }
    let b = stereo.finish().unwrap().texture.mfcc.unwrap();
    assert!(a.std_dev().iter().any(|&v| v > 1.0));
    assert!(a.similarity(&b) > 1.0 - 1e-12);
    assert_eq!(Mfcc::from_stats(*a.mean(), *a.std_dev()), Some(a));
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
