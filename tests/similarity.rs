use sonorill::{
    Analyzer, MFCC_COUNT, Metrics, Mfcc, Report, SECTIONS, SimilarityWeights, TrackFeatures,
    find_similar, find_similar_by_work,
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

fn penalty(query: TrackFeatures, candidate: TrackFeatures) -> f64 {
    let raw = query
        .similarity(&candidate, SimilarityWeights::DISCOVERY)
        .unwrap();
    raw.score - query.discovery_score(&candidate).unwrap()
}

#[test]
fn discovery_ranking_penalizes_only_short_candidates_of_longer_queries() {
    let mut report = analyze(&pulse(220.0, 120));
    let mut track = |seconds: u64, bpm, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.rhythm.bpm = bpm;
        report.texture.spectral_modulation = motion;
        report.features().unwrap()
    };
    let query = track(90, Some(120.0), Some([0.2; 24]));
    let long = track(120, Some(120.0), None);
    let minute = track(60, None, None);
    let short = track(30, Some(120.0), None);
    let raw = |a: TrackFeatures, b| {
        a.similarity(&b, SimilarityWeights::DISCOVERY)
            .unwrap()
            .score
    };
    assert_eq!(raw(query, short), raw(short, query));
    assert_eq!(penalty(short, query), 0.0);
    assert_eq!(penalty(minute, short), 0.0);
    assert_eq!(penalty(query, minute), 0.0);
    assert!((penalty(long, short) - 0.02).abs() < 1e-12);
    assert!((penalty(query, short) - 0.005).abs() < 1e-12);

    // Missing tempo on either side puts a ceiling on the relief.
    let unknown = track(30, None, Some([0.2; 24]));
    let no_tempo = track(90, None, Some([0.2; 24]));
    assert!((penalty(query, unknown) - 0.0175).abs() < 1e-12);
    assert!((penalty(no_tempo, short) - 0.0175).abs() < 1e-12);
    let far = track(30, Some(160.0), None);
    let similar_motion = track(30, Some(160.0), Some([0.2; 24]));
    assert!((penalty(query, far) - 0.015).abs() < 1e-12);
    assert!((penalty(query, similar_motion) - 0.005).abs() < 1e-12);
    let longer = track(45, Some(160.0), None);
    let close = track(45, Some(120.0), None);
    assert!((penalty(query, longer) - 0.004375).abs() < 1e-12);
    assert!((penalty(query, close) - 0.002).abs() < 1e-12);
    let clip = track(6, Some(120.0), Some([0.2; 24]));
    assert!((penalty(query, clip) - 0.0342).abs() < 1e-12);
}

#[test]
fn discovery_can_recover_a_tempo_match_near_two_minutes() {
    let mut report = analyze(&tone(440.0));
    let mut track = |seconds: u64, bpm| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.rhythm.bpm = bpm;
        report.features().unwrap()
    };
    let query = track(118, Some(120.0));
    let close = track(32, Some(121.0));
    let unknown = track(45, None);
    let raw = |b| {
        query
            .similarity(&b, SimilarityWeights::DISCOVERY)
            .unwrap()
            .score
    };
    assert!(raw(close) < raw(unknown));
    assert!(query.discovery_score(&close).unwrap() > query.discovery_score(&unknown).unwrap());
    let transition = track(119, Some(120.0));
    let long = track(120, Some(120.0));
    let score = |q: &TrackFeatures| q.discovery_score(&close).unwrap();
    assert!((score(&transition) - (score(&query) + score(&long)) / 2.0).abs() < 1e-12);
    assert!(long.discovery_score(&close).unwrap() < long.discovery_score(&unknown).unwrap());
}

#[test]
fn discovery_restricts_short_matches_when_the_tempo_masks_a_disagreement() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.texture.onset_correlation = None;
    let mut track = |seconds: u64, bpm, pulse, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.rhythm.bpm = bpm;
        report.metrics.rhythm = pulse;
        report.texture.spectral_modulation = motion;
        report.features().unwrap()
    };
    let bpm = Some(120.0);
    let steady = Some([0.2; 24]);
    let varied = Some([0.7; 24]);
    let earlier = track(100, bpm, 1.0, steady);
    let later = track(110, bpm, 1.0, steady);
    let close = track(24, bpm, 1.0, steady);
    let wrong_motion = track(24, bpm, 1.0, varied);
    let wrong_pulse = track(24, bpm, 0.0, steady);
    let no_motion = track(24, bpm, 1.0, None);
    let no_tempo = track(24, None, 1.0, varied);
    assert_eq!(
        later.similarity(&close, SimilarityWeights::DISCOVERY),
        later.similarity(&wrong_motion, SimilarityWeights::DISCOVERY)
    );
    assert!((penalty(earlier, wrong_motion) - 0.015552).abs() < 1e-12);
    assert!((penalty(later, close) - 0.015552).abs() < 1e-12);
    assert_eq!(penalty(later, no_motion), penalty(later, close));
    for clip in [wrong_motion, wrong_pulse, no_tempo] {
        assert!((penalty(later, clip) - 0.024).abs() < 1e-12);
        assert_eq!(penalty(clip, later), 0.0);
    }
    // A moderate difference in motion alone cannot erase all the
    // duration-based relief for very short clips.
    let brief = track(7, bpm, 1.0, Some([0.42; 24]));
    assert!((penalty(earlier, brief) - penalty(later, brief)).abs() < 1e-12);
    for seconds in [30, 31, 35, 45] {
        let longer = track(seconds, bpm, 0.0, varied);
        assert_eq!(penalty(earlier, longer), penalty(later, longer));
    }
}

#[test]
fn discovery_limits_unconfirmed_clips_without_discarding_rhythm_matches() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.texture.onset_correlation = None;
    let mut track = |seconds: u64, bpm, pulse, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.rhythm.bpm = bpm;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.texture.spectral_modulation = motion;
        report.features().unwrap()
    };
    for tempo in [None, Some(120.0)] {
        let steady = Some([0.2; 24]);
        let varied = Some([0.7; 24]);
        let clip = track(24, tempo, 0.8, varied);
        let start = track(105, tempo, 1.0, steady);
        let halfway = track(107, tempo, 1.0, steady);
        assert!((penalty(start, clip) - 0.024).abs() < 1e-12);
        assert!((penalty(halfway, clip) - 0.0304).abs() < 1e-12);
        for seconds in [110, 119, 120, 210] {
            let query = track(seconds, tempo, 1.0, steady);
            let closer = track(24, tempo, 1.0, varied);
            let unknown = track(24, tempo, 0.8, None);
            assert_eq!(penalty(clip, query), 0.0);
            assert!((penalty(query, clip) - 0.04).abs() < 1e-12);
            assert!((penalty(query, closer) - 0.024).abs() < 1e-12);
            assert!(penalty(query, unknown) <= 0.024 + 1e-12);
            for (length, expected) in [(25, 0.04), (27, 0.0355), (29, 0.04 * 31.0 / 60.0)] {
                let excerpt = track(length, tempo, 0.8, varied);
                assert!((penalty(query, excerpt) - expected).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn discovery_restores_only_the_motion_penalty_for_a_brief_dynamic_performance() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.texture.onset_correlation = None;
    report.metrics.dynamics = 0.5;
    report.metrics.contrast = 1.0;
    report.peak = 1.0;
    report.rms = 0.15;
    let mut track = |seconds: u64, pulse, motion, end| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.metrics.level_contour[SECTIONS - 1] = end;
        report.texture.spectral_modulation = Some([motion; 24]);
        report.features().unwrap()
    };
    let fading = track(24, 0.8, 1.0, 0.0);
    let cut = track(24, 0.8, 1.0, 0.5);
    let matching = track(24, 0.8, 0.0, 0.0);
    for (seconds, expected) in [(119, 0.04), (120, 0.04), (124, 0.032), (128, 0.024)] {
        let query = track(seconds, 1.0, 0.0, 0.0);
        assert!((penalty(query, fading) - expected).abs() < 1e-12);
        assert!((penalty(query, cut) - 0.04).abs() < 1e-12);
        assert_eq!(penalty(fading, query), 0.0);
    }
    let query = track(256, 1.0, 0.0, 0.0);
    assert!((penalty(query, fading) - penalty(query, matching)).abs() < 1e-12);
    let fragment = track(12, 0.8, 1.0, 0.0);
    assert!((penalty(query, fragment) - 0.04).abs() < 1e-12);
}

#[test]
fn discovery_limits_short_coverage_without_counting_multiple_gaps_twice() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.texture.onset_correlation = None;
    let mut track = |seconds: u64, peak: f32, sustain: f64, pulse, band, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.peak = peak;
        report.rms = f64::from(peak) * sustain;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.spectrum.band_power.fill(0.0);
        report.spectrum.band_power[band] = 1.0;
        report.texture.spectral_modulation = motion;
        report.features().unwrap()
    };
    let measured = Some([0.0; 24]);
    let query = track(320, 1.0, 0.25, 1.0, 2, measured);
    let quieter = track(320, 0.25, 0.25, 1.0, 2, measured);
    let dynamic = track(320, 1.0, 0.15, 1.0, 2, measured);
    let different = Some([0.25; 24]);
    let clip = track(30, 1.0, 0.2, 0.8, 2, different);
    let other = track(30, 1.0, 0.2, 0.8, 3, different);
    let aligned = track(30, 1.0, 0.2, 1.0, 3, different);
    let similar_motion = track(30, 1.0, 0.2, 0.8, 3, measured);
    let missing = track(30, 1.0, 0.2, 0.8, 3, None);
    assert_eq!(query.discovery_score(&clip), quieter.discovery_score(&clip));
    for (a, b) in [(query, clip), (query, other), (dynamic, other)] {
        assert!((penalty(a, b) - 0.025).abs() < 1e-12);
    }
    for (a, b) in [(dynamic, clip), (query, aligned), (query, missing)] {
        assert!((penalty(a, b) - 0.02).abs() < 1e-12);
    }
    assert!((penalty(query, similar_motion) - 0.02).abs() < 1e-12);
    let longer = track(45, 1.0, 0.2, 0.8, 2, different);
    assert!((penalty(query, longer) - 0.01).abs() < 1e-12);
    let extended = track(480, 1.0, 0.25, 1.0, 2, measured);
    assert!((penalty(extended, longer) - 0.015_625).abs() < 1e-12);
    let minute = track(60, 1.0, 0.2, 0.8, 2, measured);
    assert_eq!(penalty(query, minute), 0.0);
}

#[test]
fn discovery_checks_the_envelope_of_a_high_scoring_excerpt() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.bpm = None;
    report.rhythm.beat_frames.clear();
    report.metrics.contrast = 0.0;
    report.texture.onset_correlation = None;
    report.texture.mfcc_correlations = None;
    let mut track = |seconds: u64, pulse, mean: Option<f32>, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.texture.mfcc =
            mean.map(|m| Mfcc::from_stats([m; MFCC_COUNT], [0.0; MFCC_COUNT]).unwrap());
        report.texture.spectral_modulation = motion;
        report.features().unwrap()
    };
    let measured = Some([0.0; 24]);
    let different = Some([0.25; 24]);
    let clip = track(30, 0.8, Some(5.0), different);
    let query = track(240, 1.0, Some(0.0), measured);
    let raw = query
        .similarity(&clip, SimilarityWeights::DISCOVERY)
        .unwrap();
    assert!(raw.score >= 0.8);
    assert_eq!(clip.discovery_score(&query), Some(raw.score));
    // A 30 s candidate starts to lose extra credit after 120 + 1.5 * 30 s.
    for (duration, expected) in [(165, 0.02), (180, 0.03), (195, 0.04)] {
        let q = track(duration, 1.0, Some(0.0), measured);
        assert!((penalty(q, clip) - expected).abs() < 1e-12);
    }
    for candidate in [
        track(30, 0.8, Some(0.0), different),
        track(30, 0.8, Some(5.0), measured),
        track(30, 0.8, None, different),
        track(30, 0.8, Some(5.0), None),
        track(30, 1.0, Some(5.0), different),
    ] {
        assert!((penalty(query, candidate) - 0.02).abs() < 1e-12);
    }
    let halfway = track(40, 0.8, Some(5.0), different);
    let base = 0.04_f64 * (1.0 - 40.0 / 60.0);
    assert!((penalty(query, halfway) - base.midpoint(0.04)).abs() < 1e-12);
    let longer = track(48, 0.8, Some(5.0), different);
    assert!((penalty(query, longer) - 0.008).abs() < 1e-12);
}

#[test]
fn discovery_needs_tempo_and_rhythm_to_support_a_fade_across_envelopes() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.metrics.contrast = 0.9;
    report.metrics.dynamics = 0.5;
    report.texture.onset_correlation = None;
    report.texture.mfcc_correlations = None;
    let mut track = |seconds: u64, mean, motion, bpm, pulse, tail| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.rhythm.bpm = bpm;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.metrics.level_contour[SECTIONS - 1] = tail;
        report.texture.mfcc = Mfcc::from_stats([mean; MFCC_COUNT], [0.0; MFCC_COUNT]);
        report.texture.spectral_modulation = Some([motion; 24]);
        report.features().unwrap()
    };
    let tempo = Some(120.0);
    let query = track(240, 0.0, 0.0, tempo, 1.0, 0.0);
    let fading = track(30, 5.0, 0.25, tempo, 0.8, 0.0);
    assert!((penalty(query, fading) - 0.02).abs() < 1e-12);
    for clip in [
        track(30, 5.0, 0.25, None, 0.8, 0.0),
        track(30, 5.0, 0.25, Some(90.0), 0.8, 0.0),
        track(30, 5.0, 0.25, tempo, 0.65, 0.0),
        track(30, 5.0, 0.25, tempo, 0.8, 0.1),
    ] {
        assert!((penalty(query, clip) - 0.04).abs() < 1e-12);
    }
}

#[test]
fn discovery_limits_fragments_shorter_than_both_twelve_seconds_and_a_section() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.rms = f64::from(report.peak) * 0.15;
    report.texture.onset_correlation = None;
    let mut track = |seconds: u64, pulse, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.texture.spectral_modulation = motion;
        report.features().unwrap()
    };
    let measured = Some([0.0; 24]);
    let shorter = track(128, 1.0, measured);
    let longer = track(256, 1.0, measured);
    let clip = track(9, 0.8, measured);
    let base = 0.04 * (1.0 - 9.0 / 60.0);
    assert!((penalty(shorter, clip) - base).abs() < 1e-12);
    assert!((penalty(longer, clip) - 0.04).abs() < 1e-12);
    assert!((penalty(longer, track(9, 0.8, None)) - base).abs() < 1e-12);
    assert!((penalty(longer, track(9, 1.0, measured)) - base).abs() < 1e-12);
    assert!((penalty(longer, track(12, 0.8, measured)) - 0.032).abs() < 1e-12);
}

#[test]
fn discovery_can_promote_a_longer_recording_with_a_similar_dynamic_profile() {
    let mut report = analyze(&tone(440.0));
    report.rhythm = sonorill::Rhythm::default();
    report.texture.onset_correlation = None;
    report.metrics.contrast = 0.0;
    report.texture.spectral_change = Some([0.02; 24]);
    report.texture.spectral_modulation = Some([0.25; 24]);
    let mut track = |seconds: u64, peak: f32, sustain: f64, rhythm| {
        report.frames = seconds * u64::from(report.sample_rate);
        report.peak = peak;
        report.rms = sustain * f64::from(peak);
        report.metrics.rhythm = rhythm;
        report.metrics.density = rhythm;
        report.features().unwrap()
    };
    let query = track(128, 1.0, 0.25, 1.0);
    let candidate = track(64, 1.0, 0.25, 0.76);
    let closer_pulse = track(64, 1.0, 0.40, 0.80);
    let raw = |b| {
        query
            .similarity(b, SimilarityWeights::DISCOVERY)
            .unwrap()
            .score
    };
    let score = |b| query.discovery_score(b).unwrap();
    assert!(raw(&closer_pulse) > raw(&candidate));
    assert!(score(&closer_pulse) < score(&candidate));
    assert_eq!(score(&closer_pulse), raw(&closer_pulse));
    let quieter = track(64, 0.5, 0.25, 0.76);
    assert_eq!(score(&candidate), score(&quieter));
    assert_eq!(candidate.discovery_score(&query), Some(raw(&candidate)));
    assert!((score(&candidate) - raw(&candidate) - (1.0 - raw(&candidate)) / 4.0).abs() < 1e-12);
    assert_eq!(score(&query), raw(&query));

    let partial = track(124, 1.0, 0.25, 1.0);
    let shorter = track(62, 1.0, 0.25, 0.76);
    assert!((penalty(partial, shorter) - penalty(query, candidate) / 4.0).abs() < 1e-12);
    assert_eq!(penalty(track(120, 1.0, 0.25, 1.0), candidate), 0.0);
    assert_eq!(penalty(query, track(60, 1.0, 0.25, 0.76)), 0.0);
}

#[test]
fn discovery_requires_both_average_and_intermittent_band_motion_for_a_boost() {
    let mut report = analyze(&tone(440.0));
    report.frames = 180 * u64::from(report.sample_rate);
    report.rhythm = sonorill::Rhythm::default();
    report.metrics.contrast = 0.0;
    report.texture.onset_correlation = None;
    let mut track = |pulse, change: Option<f64>, modulation: Option<f64>| {
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.metrics.dynamics = pulse;
        report.texture.spectral_change = change.map(|x| [x; 24]);
        report.texture.spectral_modulation = modulation.map(|x| [x; 24]);
        report.features().unwrap()
    };
    let query = track(1.0, Some(0.02), Some(0.25));
    let matching = track(0.0, Some(0.02), Some(0.25));
    assert!((penalty(query, matching) + 0.04).abs() < 1e-12);
    let partial = track(0.0, Some(0.025), Some(0.40));
    // Relative change and modulation contribute 0.8 and 0.5 respectively.
    assert!((penalty(query, partial) + 0.04 * 0.4_f64.sqrt()).abs() < 1e-12);
    for other in [
        track(0.0, None, Some(0.25)),
        track(0.0, Some(0.02), None),
        track(0.0, Some(0.04), Some(0.25)),
        track(0.0, Some(0.02), Some(0.50)),
    ] {
        assert_eq!(penalty(query, other), 0.0);
        assert_eq!(penalty(other, query), 0.0);
    }
}

// A fixed performance with independently adjustable pulse strength.
// No recording identifiers or waveform samples enter the ranking.
fn edition(strength: f64) -> Report {
    let mut report = analyze(&tone(440.0));
    report.frames = 180 * u64::from(report.sample_rate);
    report.rhythm.bpm = Some(120.0);
    report.rhythm.beat_frames = (0..360)
        .map(|i| i * u64::from(report.sample_rate) / 2)
        .collect();
    report.metrics.rhythm = strength;
    report.metrics.density = strength;
    report.metrics.contrast = 0.5;
    report.metrics.level_contour = std::array::from_fn(|i| if i % 2 == 0 { 1.0 } else { 0.5 });
    report.texture.onset_correlation = None;
    report.texture.spectral_change = Some([0.02; 24]);
    report.texture.spectral_modulation = Some([0.25; 24]);
    report.tonality.chroma = [0.0; 12];
    report.tonality.chroma[0] = 1.0;
    report
}

#[test]
fn discovery_recognizes_aligned_editions_without_stacking_bonuses() {
    let query = edition(1.0).features().unwrap();
    let mut other = edition(0.0);
    let version = other.features().unwrap();
    other.tonality.chroma.rotate_left(1);
    let unrelated = other.features().unwrap();
    other.metrics.rhythm = 0.5;
    other.metrics.density = 0.5;
    let closer_pulse = other.features().unwrap();
    let raw = |b| {
        query
            .similarity(b, SimilarityWeights::DISCOVERY)
            .unwrap()
            .score
    };
    let score = |b| query.discovery_score(b).unwrap();

    assert_eq!(raw(&version), raw(&unrelated));
    assert!(raw(&version) < raw(&closer_pulse));
    assert!(score(&version) > score(&closer_pulse));
    let gap = 1.0 - raw(&version);
    assert!((score(&version) - raw(&version) - 0.75 * gap).abs() < 1e-12);
    assert!((score(&unrelated) - raw(&unrelated) - 0.25 * gap).abs() < 1e-12);
    assert_eq!(version.discovery_score(&query), Some(score(&version)));
    assert_eq!(score(&query), raw(&query));
}

#[test]
fn discovery_requires_pitch_contrast_level_motion_and_observed_beats() {
    let query = edition(1.0).features().unwrap();
    let mut candidate = edition(0.0);
    // Disable the separate timbre bonus to isolate version evidence.
    candidate.texture.spectral_modulation = None;
    let gain = |r: &Report| -penalty(query, r.features().unwrap());
    assert!(gain(&candidate) > 0.04);
    let chroma = candidate.tonality.chroma;
    for flat in [[0.0; 12], [1.0 / 12.0; 12]] {
        candidate.tonality.chroma = flat;
        assert_eq!(gain(&candidate), 0.0);
    }
    candidate.tonality.chroma = chroma;
    let levels = candidate.metrics.level_contour;
    candidate.metrics.level_contour.reverse();
    assert_eq!(gain(&candidate), 0.0);
    candidate.metrics.level_contour.fill(1.0);
    assert_eq!(gain(&candidate), 0.0);
    candidate.metrics.level_contour = levels;
    candidate.rhythm.bpm = None;
    assert_eq!(gain(&candidate), 0.0);
    candidate.rhythm.bpm = Some(125.0);
    assert_eq!(gain(&candidate), 0.0);
    candidate.rhythm.bpm = Some(120.0);
    candidate.rhythm.beat_frames.truncate(352);
    assert_eq!(gain(&candidate), 0.0);
    candidate.rhythm.beat_frames.clear();
    assert_eq!(gain(&candidate), 0.0);
}

#[test]
fn discovery_caps_version_credit_and_rejects_shared_tiny_fluctuations() {
    let mut a = edition(1.0);
    let mut b = edition(0.0);
    // Force distinct timbres so the absolute cap binds before the gap to 1.0.
    a.spectrum.band_power.fill(0.0);
    a.spectrum.band_power[1] = 1.0;
    b.spectrum.band_power.fill(0.0);
    b.spectrum.band_power[3] = 1.0;
    b.texture.mfcc = None;
    b.texture.spectral_change = None;
    let gain = |a: &Report, b: &Report| -penalty(a.features().unwrap(), b.features().unwrap());
    assert!((gain(&a, &b) - 0.12).abs() < 1e-12);
    assert_eq!(gain(&a, &b), gain(&b, &a));

    // A tiny common ripple would have perfect normalized correlation.
    let levels = a.metrics.level_contour;
    for track in [&mut a, &mut b] {
        track.metrics.level_contour = levels.map(|x| 0.5 + 0.001 * x);
    }
    assert_eq!(gain(&a, &b), 0.0);
    for track in [&mut a, &mut b] {
        track.metrics.level_contour = levels;
        track.tonality.chroma.fill(1.0 / 12.0);
        track.tonality.chroma[0] += 0.001;
        track.tonality.chroma[1] -= 0.001;
    }
    assert_eq!(gain(&a, &b), 0.0);
}

#[test]
fn discovery_version_evidence_fades_on_both_sides_of_a_duration_match() {
    let mut a = edition(1.0);
    let mut b = edition(0.0);
    b.texture.spectral_change = None;
    for seconds in [180, 122, 121, 120, 119] {
        let frames = seconds * u64::from(a.sample_rate);
        a.frames = frames;
        b.frames = frames;
        a.rhythm.beat_frames.retain(|&n| n < frames);
        b.rhythm.beat_frames.retain(|&n| n < frames);
        let query = a.features().unwrap();
        for gap in [0, 250, 500, 750, 1000, 1250] {
            b.frames = frames + gap * u64::from(b.sample_rate) / 1000;
            let other = b.features().unwrap();
            let score = query
                .similarity(&other, SimilarityWeights::DISCOVERY)
                .unwrap()
                .score;
            let span = ((seconds as f64 - 120.0) / 2.0).clamp(0.0, 1.0);
            let timing = (2.0 - gap as f64 / 500.0).clamp(0.0, 1.0);
            let expected = (0.75 * (1.0 - score)).min(0.12) * span * timing;
            assert!((penalty(query, other) + expected).abs() < 1e-12);
            assert_eq!(penalty(query, other), penalty(other, query));
        }
    }
}

#[test]
fn discovery_adjustment_varies_continuously_with_duration_for_fixed_features() {
    let mut report = analyze(&tone(440.0));
    let rate = u64::from(report.sample_rate);
    report.rhythm.beat_frames.clear();
    report.texture.onset_correlation = None;
    report.metrics.dynamics = 0.5;
    report.metrics.contrast = 1.0;
    report.metrics.level_contour[SECTIONS - 1] = 0.0;
    let mut track = |frames, sustain: f64, pulse, motion| {
        report.frames = frames;
        report.rms = sustain * f64::from(report.peak);
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.texture.spectral_modulation = Some([motion; 24]);
        report.features().unwrap()
    };
    for (sustain, motion) in [(0.15, 1.0), (0.2, 0.25), (0.3, 0.0)] {
        for seconds in [120, 128, 192, 256, 320, 480, 640] {
            let n = seconds * rate;
            let before = track(n - 1, sustain, 1.0, 0.0);
            let query = track(n, sustain, 1.0, 0.0);
            let after = track(n + 1, sustain, 1.0, 0.0);
            let mut last = 0.04;
            for d in 1..=65 {
                let frames = d * rate;
                for k in [frames - 1, frames, frames + 1] {
                    let candidate = track(k, 0.15, 0.8, motion);
                    let loss = penalty(query, candidate);
                    assert!(loss.abs() <= 0.04 + 1e-12 && loss <= last + 1e-12);
                    if k <= 60 * rate {
                        assert!(loss >= 0.0);
                    } else {
                        assert!(loss <= 0.0);
                    }
                    assert!((loss - penalty(before, candidate)).abs() < 1e-5);
                    assert!((loss - penalty(after, candidate)).abs() < 1e-5);
                    if k >= frames {
                        assert!((loss - last).abs() < 1e-5);
                    }
                    last = loss;
                }
            }
        }
    }
}

#[test]
fn discovery_requires_both_rhythm_and_structure_to_confirm_a_moderate_gap() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.beat_frames.clear();
    report.texture.onset_correlation = None;
    let mut track = |seconds: u64, pulse, dynamics, motion| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.metrics.rhythm = pulse;
        report.metrics.density = pulse;
        report.metrics.dynamics = dynamics;
        report.texture.spectral_modulation = Some([motion; 24]);
        report.features().unwrap()
    };
    let query = track(120, 1.0, 0.0, 0.0);
    // A band score of 0.575 is halfway across the transition.
    let motion = (1.0 / 0.575 - 1.0) / 4.0;
    let rhythm_only = track(24, 0.6, 0.0, motion);
    let structure_only = track(24, 0.8, 1.0, motion);
    let both = track(24, 0.6, 1.0, motion);
    assert!((penalty(query, rhythm_only) - 0.024).abs() < 1e-12);
    assert!((penalty(query, structure_only) - 0.024).abs() < 1e-12);
    assert!((penalty(query, both) - 0.032).abs() < 1e-12);
}

#[test]
fn discovery_fades_brief_clips_earlier_than_longer_matches() {
    let mut report = analyze(&tone(440.0));
    let mut track = |seconds: u64| {
        report.frames = u64::from(report.sample_rate) * seconds;
        report.rhythm.bpm = Some(120.0);
        report.features().unwrap()
    };
    let early = track(115);
    let late = track(118);
    let end = track(120);
    let brief = track(20);
    let longer = track(25);
    let expected = 0.4 * penalty(early, brief) + 0.6 * penalty(end, brief);
    assert!((penalty(late, brief) - expected).abs() < 1e-12);
    assert_eq!(penalty(late, longer), penalty(early, longer));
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
    let mono = analyze(&samples);
    let original = mono.features().unwrap();
    let stereo: Vec<_> = samples.iter().flat_map(|s| [s * 0.25, -s * 0.25]).collect();
    let mut analyzer = Analyzer::new(8000, 2).unwrap();
    for chunk in stereo.chunks(133) {
        analyzer.process(chunk).unwrap();
    }
    let stereo = analyzer.finish().unwrap();
    let edges = mono.texture.spectral_edges.unwrap();
    let scaled = stereo.texture.spectral_edges.unwrap();
    assert!(edges.iter().zip(scaled).all(|(x, y)| (x - y).abs() < 1e-12));
    let other = stereo.features().unwrap();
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

#[test]
fn moving_between_tones_in_one_band_is_distinct_from_holding_each_tone() {
    let make = |switch_after: usize, low: f64, high: f64| {
        let mut stream = Analyzer::new(44_100, 1).unwrap();
        for i in 0..(4 * 44_100) {
            let hz = if (i / switch_after).is_multiple_of(2) {
                low
            } else {
                high
            };
            stream
                .process(&[(0.5 * (TAU * hz * i as f64 / 44_100.0).sin()) as f32])
                .unwrap();
        }
        stream.finish().unwrap()
    };
    // Different pitches with similar motion versus the same pitches held
    // for two seconds each. All four tones lie in the 500–2000 Hz band.
    let seed = make(4410, 600.0, 1400.0);
    let moving = make(4410, 620.0, 1420.0);
    let sustained = make(88_200, 600.0, 1400.0);
    for r in [&seed, &moving, &sustained] {
        assert!(r.spectrum.band_power[3] > 0.99);
        assert!(r.texture.spectral_change.is_some());
    }
    let tracks = BTreeMap::from([
        ("seed", seed.features().unwrap()),
        ("moving", moving.features().unwrap()),
        ("held", sustained.features().unwrap()),
    ]);
    let hits = find_similar(&tracks, &"seed", 2, SimilarityWeights::SOUND);
    assert_eq!(*hits[0].id, "moving", "{hits:?}");
    assert!(hits[0].similarity.timbre > hits[1].similarity.timbre);
}

#[test]
fn attack_timing_counts_even_without_beats_and_missing_measurements_are_neutral() {
    let mut report = analyze(&pulse(330.0, 120));
    let mut attacks = vec![0.0; 8000 * 5];
    for sample in attacks.iter_mut().step_by(2000) {
        *sample = 0.9;
    }
    let texture = analyze(&attacks).texture;
    assert!(texture.onset_correlation.is_some());
    assert!(report.texture.onset_correlation.is_some());

    // Hold all other descriptors constant, including the absent beat list.
    report.rhythm = Default::default();
    let seed = report.features().unwrap();
    report.texture.onset_correlation = texture.onset_correlation;
    let comparison = seed
        .similarity(&report.features().unwrap(), SimilarityWeights::STYLE)
        .unwrap();
    assert_eq!(comparison.tempo, None);
    assert!(comparison.rhythm < 0.99);
    assert_eq!(comparison.timbre, 1.0);
    report.texture = Default::default();
    let fallback = seed
        .similarity(&report.features().unwrap(), SimilarityWeights::STYLE)
        .unwrap();
    assert_eq!(fallback.score, 1.0);
}

#[test]
fn excerpt_timbre_fades_by_relative_and_absolute_duration_in_both_directions() {
    let mut report = analyze(&tone(220.0));
    let mut descriptor = |seconds: f64, band: Option<usize>, moving: bool| {
        report.frames = (seconds * 8000.0) as u64;
        report.texture.spectral_edges = band.map(|i| {
            let mut edges = [0.0; 24];
            edges[i] = 0.5;
            edges
        });
        report.texture.spectral_change = moving.then_some([0.02; 24]);
        report.features().unwrap()
    };
    let compare = |a: TrackFeatures, b: TrackFeatures| {
        let weights = SimilarityWeights {
            timbre: 1,
            ..SimilarityWeights::ZERO
        };
        let sim = a.similarity(&b, weights).unwrap();
        assert_eq!(sim, b.similarity(&a, weights).unwrap());
        assert_eq!(sim.score, sim.timbre);
        sim.score
    };
    let full = descriptor(96.0, Some(10), true);
    let mut short = |s| descriptor(s, Some(3), true);
    let mut score = |s| compare(full, short(s));
    let strongest = score(5.0);
    assert!((0.5..1.0).contains(&strongest));
    assert_eq!(score(1.0), 1.0);
    assert_eq!(score(2.0), 1.0);
    assert!((score(3.0) - (1.0 + strongest) / 2.0).abs() < 1e-12);
    assert_eq!(score(4.0), strongest);
    assert_eq!(score(6.0), strongest);
    assert!((score(8.0) - (1.0 + 2.0 * strongest) / 3.0).abs() < 1e-12);
    assert_eq!(score(12.0), 1.0);
    assert_eq!(score(96.0), 1.0);

    let clip = descriptor(4.0, Some(3), true);
    assert_eq!(compare(clip, descriptor(48.0, Some(10), true)), 1.0);
    let mid = compare(clip, descriptor(64.0, Some(10), true));
    assert!((mid - (1.0 + strongest) / 2.0).abs() < 1e-12);

    let long = descriptor(480.0, Some(10), true);
    assert_eq!(compare(long, descriptor(8.0, Some(3), true)), strongest);
    let half = compare(long, descriptor(12.0, Some(3), true));
    assert!((half - (1.0 + strongest) / 2.0).abs() < 1e-12);
    assert_eq!(compare(long, descriptor(16.0, Some(3), true)), 1.0);
    assert_eq!(compare(long, descriptor(4.0, Some(10), true)), 1.0);
    assert_eq!(compare(long, descriptor(4.0, None, true)), 1.0);
    assert_eq!(compare(long, descriptor(4.0, Some(3), false)), 1.0);
}

fn uniform_texture(seconds: u64, motion: f64, contrast: f64) -> TrackFeatures {
    let mut report = analyze(&[0.5]);
    report.frames = seconds * u64::from(report.sample_rate);
    report.texture.spectral_change = Some([motion; 24]);
    report.texture.spectral_edges = Some([contrast; 24]);
    report.features().unwrap()
}

#[test]
fn excerpts_with_different_motion_levels_prefer_the_same_spectral_pattern() {
    // The distractor matches the amount of motion more closely. Only
    // the other candidate has comparable changes in time and frequency.
    let matched = uniform_texture(180, 0.030, 0.030);
    let distractor = uniform_texture(180, 0.020, 0.050);
    for level in [0.017, 0.023] {
        let tracks = BTreeMap::from([
            (0, uniform_texture(6, level, level)),
            (1, distractor),
            (2, matched),
        ]);
        for weights in [SimilarityWeights::SOUND, SimilarityWeights::BALANCED] {
            let hits = find_similar(&tracks, &0, 2, weights);
            assert_eq!(*hits[0].id, 2);
            assert!(hits[0].similarity.timbre > hits[1].similarity.timbre);
        }
    }
}

#[test]
fn a_shorter_candidate_does_not_win_just_by_skipping_local_comparisons() {
    let query = uniform_texture(6, 0.02, 0.03);
    let reference = uniform_texture(180, 0.02, 0.04);
    let similarity = |track| {
        query
            .similarity(&track, SimilarityWeights::SOUND)
            .unwrap()
            .timbre
    };
    // The reference has matching motion and a modest change in band
    // contrast. A worse match must stay behind it throughout the fade.
    for seconds in [30, 48, 64, 96, 180] {
        let distractor = uniform_texture(seconds, 0.025, 0.055);
        assert!(similarity(reference) > similarity(distractor), "{seconds}");
    }
}

#[test]
fn local_spectral_contrast_tolerates_small_pitch_shifts_and_quiet_bands() {
    let mut report = analyze(&tone(220.0));
    let mut at = |seconds, band: usize, amount| {
        report.frames = seconds * 8000_u64;
        let mut edges = [0.0; 24];
        edges[band] = amount;
        report.texture.spectral_edges = Some(edges);
        report.texture.spectral_change = Some([0.0; 24]);
        report.features().unwrap()
    };
    let compare = |a: TrackFeatures, b| a.similarity(&b, SimilarityWeights::SOUND).unwrap().timbre;
    let seed = at(6, 8, 0.25);
    assert!(compare(seed, at(144, 9, 0.25)) > compare(seed, at(144, 13, 0.25)));
    assert!(compare(at(6, 0, 1e-10), at(144, 23, 1e-10)) > 0.999999);
    assert_eq!(compare(at(6, 0, 0.0), at(144, 23, 0.0)), 1.0);
}

#[test]
fn discovery_uses_band_modulation_when_both_tracks_have_enough_context() {
    let rate = 44_100;
    let mut analyzer = Analyzer::new(rate, 1).unwrap();
    let input: Vec<_> = (0..rate)
        .map(|i| (TAU * 220.0 * f64::from(i) / f64::from(rate)).sin() as f32)
        .collect();
    analyzer.process(&input).unwrap();
    let mut report = analyzer.finish().unwrap();
    assert!(report.texture.spectral_modulation.is_some());
    let mut track = |seconds: u64, modulation: Option<f64>| {
        report.frames = u64::from(rate) * seconds;
        report.texture.spectral_modulation = modulation.map(|v| [v; 24]);
        report.features().unwrap()
    };
    let seed = track(64, Some(0.25));
    let weights = SimilarityWeights::DISCOVERY;
    let compare = |other| seed.similarity(&other, weights).unwrap();
    let different = track(64, Some(0.75));
    let full = compare(different);
    assert_eq!(Some(full), different.similarity(&seed, weights));
    assert_eq!(full.timbre, 1.0 - 3.0 / 128.0);
    assert_eq!(full.tempo, None);
    assert_eq!(
        full.score,
        (60.0 * full.timbre + 15.0 * full.rhythm + 20.0 * full.structure) / 95.0
    );
    assert_eq!(compare(track(64, None)).timbre, 1.0);
    assert_eq!(compare(track(32, Some(0.75))).timbre, 1.0);
    assert_eq!(compare(track(48, Some(0.75))).timbre, 1.0 - 3.0 / 256.0);
    assert_eq!(compare(track(1024, Some(0.75))).timbre, 1.0);
    // A small change is continuous until the cap. A single extreme
    // band cannot lower the score any further.
    let near = compare(track(64, Some(0.26))).timbre;
    assert!((near - (1.0 + 0.375 * (1.0 / 1.04 - 1.0))).abs() < 1e-12);
    assert!(full.timbre < near && near < 1.0);
    report.frames = u64::from(rate) * 64;
    let mut one_band = [0.25; 24];
    one_band[20] += 6.0;
    report.texture.spectral_modulation = Some(one_band);
    assert_eq!(compare(report.features().unwrap()).timbre, full.timbre);
    let catalog = BTreeMap::from([(0, seed), (1, different), (2, seed)]);
    let hits = find_similar(&catalog, &0, 2, weights);
    assert_eq!(*hits[0].id, 2);
    assert_eq!(hits[0].similarity.score, 1.0);
}

#[test]
fn texture_retains_only_finite_bounded_values_at_extreme_rates_and_levels() {
    for rate in [1, 8_000, 44_100, 96_000, u32::MAX] {
        let mut stream = Analyzer::new(rate, 1).unwrap();
        stream
            .process(&[f32::MAX, -f32::MAX, 0.0, 0.0].repeat(12_000))
            .unwrap();
        let t = stream.finish().unwrap().texture;
        let bands = t.spectral_change.unwrap();
        assert!(bands.iter().all(|x| (0.0..=1.0).contains(x)));
        assert!(
            t.spectral_modulation
                .unwrap()
                .iter()
                .all(|x| (0.0..=400.0).contains(x))
        );
        assert!(
            t.spectral_edges
                .unwrap()
                .iter()
                .all(|x| (0.0..=1.0).contains(x))
        );
        if let Some(c) = t.onset_correlation {
            assert!(c.iter().all(|x| (-1.0..=1.0).contains(x)));
        }
        if let Some(c) = t.mfcc {
            assert!(c.mean().iter().all(|x| x.is_finite()));
            assert!(c.std_dev().iter().all(|x| x.is_finite() && *x >= 0.0));
            assert_eq!(c.similarity(&c), 1.0);
        }
        assert_eq!(t.mfcc.is_some(), t.mfcc_correlations.is_some());
        if let Some(c) = t.mfcc_correlations {
            assert!(c.values().iter().all(|&x| x != i8::MIN));
            assert_eq!(c.similarity(&c), 1.0);
        }
        if let Some(p) = t.pitch_contour {
            assert_eq!(p.similarity(&p), 1.0);
        }
    }
    assert_eq!(analyze(&[0.0; 16000]).texture, Default::default());
}

#[test]
fn work_search_selects_the_best_comparable_recording_before_limiting() {
    let mut report = analyze(&tone(220.0));
    let mut at = |bpm| {
        report.rhythm.bpm = bpm;
        report.features().unwrap()
    };
    let tracks = BTreeMap::from([
        (String::from("a1"), at(Some(120.0))),
        (String::from("a2"), at(Some(120.0))),
        (String::from("b1"), at(Some(80.0))),
        (String::from("b2"), at(Some(121.0))),
        (String::from("b3"), at(Some(121.0))),
        (String::from("c1"), at(None)),
        (String::from("c2"), at(Some(130.0))),
        (String::from("d1"), at(None)),
    ]);
    let weights = SimilarityWeights {
        tempo: 1,
        ..SimilarityWeights::ZERO
    };
    let search = |name: &str, limit| {
        find_similar_by_work(&tracks, &name.to_owned(), limit, weights, |id| &id[..1])
    };
    let hits = search("a1", 2);
    assert_eq!(
        hits.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["b2", "c2"]
    );
    assert_eq!(
        hits[0].similarity,
        tracks["a1"].similarity(&tracks["b2"], weights).unwrap()
    );
    assert_eq!(hits, search("a2", usize::MAX));
    assert_eq!(hits[..1], search("a1", 1));
    assert!(search("a1", 0).is_empty());
    assert!(search("missing", 3).is_empty());
    assert!(search("d1", 3).is_empty());
}

#[test]
fn independent_work_ids_preserve_the_plain_ranking_and_tie_breaks() {
    let same = features(&tone(440.0));
    let catalog = BTreeMap::from([(2, same), (4, same), (1, same), (3, same)]);
    for weights in [
        SimilarityWeights::SOUND,
        SimilarityWeights::STYLE,
        SimilarityWeights::ZERO,
    ] {
        for limit in 0..=4 {
            assert_eq!(
                find_similar_by_work(&catalog, &2, limit, weights, |id| id),
                find_similar(&catalog, &2, limit, weights)
            );
        }
        assert!(find_similar_by_work(&catalog, &2, 5, weights, |_| ()).is_empty());
    }
}

#[test]
fn concentrated_motion_across_registers_beats_equally_strong_diffuse_motion() {
    let mut report = analyze(&tone(440.0));
    let mut at = |first, second, third| {
        let mut changes = [0.0; 24];
        changes[..3].copy_from_slice(&[first, second, third]);
        report.texture.spectral_change = Some(changes);
        report.features().unwrap()
    };
    let seed = at(0.5, 0.0, 0.0);
    let shifted = at(0.0, 0.5, 0.0);
    let spread = at(0.0, 0.25, 0.25);
    let weights = SimilarityWeights::SOUND;
    // Both candidates have the same total motion and no shared band.
    let a = seed.similarity(&shifted, weights).unwrap();
    let b = seed.similarity(&spread, weights).unwrap();
    assert_eq!(a.timbre, 0.4375);
    assert_eq!(b.timbre, 0.34375);
    assert_eq!(a, shifted.similarity(&seed, weights).unwrap());
    assert!(a.score > b.score);
    assert!(a.score < seed.similarity(&seed, weights).unwrap().score);
    let library = BTreeMap::from([(0, seed), (1, spread), (2, shifted)]);
    assert_eq!(*find_similar(&library, &0, 1, weights)[0].id, 2);
}

#[test]
fn small_texture_changes_do_not_masquerade_as_a_different_sound_or_pulse() {
    let mut report = analyze(&tone(220.0));
    let mut at = |amount: f64| {
        let mut motion = [0.0; 24];
        motion[0] = amount.abs();
        let mut timing = [0.0; 12];
        timing[0] = amount;
        report.texture.spectral_change = Some(motion);
        report.texture.onset_correlation = Some(timing);
        report.features().unwrap()
    };
    let still = at(0.0);
    let faint = at(0.001);
    let positive = at(0.75);
    let negative = at(-0.75);
    let subtle = still.similarity(&faint, SimilarityWeights::STYLE).unwrap();
    assert!(subtle.timbre > 0.999 && subtle.rhythm > 0.999);
    let conflict = positive
        .similarity(&negative, SimilarityWeights::STYLE)
        .unwrap();
    assert_eq!(conflict.rhythm, 0.25);
    assert_eq!(conflict.timbre, 1.0);
    assert_eq!(
        conflict,
        negative
            .similarity(&positive, SimilarityWeights::STYLE)
            .unwrap()
    );
}

#[test]
fn sound_ignores_bpm_while_retaining_the_tempo_component() {
    let mut report = analyze(&tone(440.0));
    report.rhythm.bpm = Some(80.0);
    let a = report.features().unwrap();
    report.rhythm.bpm = Some(160.0);
    let b = report.features().unwrap();
    let sound = a.similarity(&b, SimilarityWeights::SOUND).unwrap();
    assert_eq!(sound.tempo, Some(0.0));
    assert_eq!(sound.score, 1.0);
    assert!(a.similarity(&b, SimilarityWeights::BALANCED).unwrap().score < 1.0);
}

#[test]
fn help_lists_the_actual_balanced_weights() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_sonorill"))
        .arg("--help")
        .output()
        .unwrap();
    let help = String::from_utf8(output.stdout).unwrap();
    let w = SimilarityWeights::default();
    assert!(output.status.success());
    assert!(help.contains(&format!(
        "timbre={},harmony={},tempo={},rhythm={},energy={},structure={}",
        w.timbre, w.harmony, w.tempo, w.rhythm, w.energy, w.structure
    )));
}

#[test]
fn contour_alignment_fades_with_the_number_of_sections_an_excerpt_covers() {
    let mut report = analyze(&tone(220.0));
    let mut track = |rate: u32, seconds: u64, reverse: bool| {
        report.frames = seconds * u64::from(rate);
        report.sample_rate = rate;
        report.metrics.level_contour = std::array::from_fn(|i| {
            if (i < SECTIONS / 2) == reverse {
                0.0
            } else {
                1.0
            }
        });
        report.metrics.contrast = 1.0;
        report.features().unwrap()
    };
    let weights = SimilarityWeights {
        structure: 1,
        ..SimilarityWeights::ZERO
    };
    // Each section takes four seconds. Reversing the shape changes no
    // order-independent features. A sample-count ratio would give wrong scores.
    let full = track(48_000, 4 * SECTIONS as u64, false);
    for (seconds, expected) in [(1, 1.0), (4, 1.0), (6, 0.7), (8, 0.4), (64, 0.4)] {
        let excerpt = track(8_000, seconds, true);
        let similarity = full.similarity(&excerpt, weights).unwrap();
        assert!((similarity.structure - expected).abs() < 1e-12, "{seconds}");
        assert_eq!(similarity.score, similarity.structure);
        assert_eq!(Some(similarity), excerpt.similarity(&full, weights));
    }
}

#[test]
fn a_short_query_prefers_matching_contrast_and_complexity_to_positional_order() {
    let mut report = analyze(&tone(330.0));
    let mut track = |seconds, reverse: bool, contrast, complexity| {
        report.frames = seconds * 8000_u64;
        report.metrics.level_contour = std::array::from_fn(|i| {
            if (i < SECTIONS / 2) == reverse {
                1.0 - contrast
            } else {
                1.0
            }
        });
        report.metrics.contrast = contrast;
        report.metrics.complexity = complexity;
        report.features().unwrap()
    };
    let brief = track(6, false, 1.0, 0.8);
    let full = track(180, false, 1.0, 0.8);
    let library = BTreeMap::from([
        ("excerpt", brief),
        ("different", track(180, false, 0.6, 0.5)),
        ("reversed", track(180, true, 1.0, 0.8)),
    ]);
    let weights = SimilarityWeights::BALANCED;
    let hits = find_similar(&library, &"excerpt", 2, weights);
    assert_eq!(*hits[0].id, "reversed");
    assert_eq!(hits[0].similarity.structure, 1.0);
    let expected = 1.0 - 0.45 * 0.4 - 0.4 * 0.3;
    assert!((hits[1].similarity.structure - expected).abs() < 1e-12);
    let same_duration = |id: &str| full.similarity(&library[id], weights).unwrap().score;
    assert!(same_duration("different") > same_duration("reversed"));
}

#[test]
fn shared_neighbors_can_change_the_best_hit_without_changing_pair_scores() {
    use sonorill::{find_neighbors, find_neighbors_by_work};
    let mut report = analyze(&tone(440.0));
    let mut tracks: BTreeMap<_, _> = [64, 63, 66, 67, 68, 69, 70, 59, 58, 57]
        .into_iter()
        .enumerate()
        .map(|(id, level)| {
            report.metrics.energy = f64::from(level) / 128.0;
            (id, report.features().unwrap())
        })
        .collect();
    let weights = SimilarityWeights {
        energy: 1,
        ..SimilarityWeights::ZERO
    };
    let direct = find_similar(&tracks, &0, usize::MAX, weights);
    let ranked = find_neighbors(&tracks, &0, usize::MAX, weights);
    assert_eq!(*direct[0].id, 1);
    // Track 1 shares three of its closest peers with the query, track 2
    // shares all four. The query and the candidate cannot vote for themselves.
    assert_eq!(
        ranked.iter().map(|m| *m.id).collect::<Vec<_>>(),
        [2, 1, 3, 4, 5, 6, 7, 8, 9]
    );
    assert!(ranked.iter().all(|hit| direct.contains(hit)));
    for n in 0..=ranked.len() {
        assert_eq!(find_neighbors(&tracks, &0, n, weights), ranked[..n]);
    }
    assert!(find_neighbors(&tracks, &99, 4, weights).is_empty());
    assert!(find_neighbors(&tracks, &0, 4, SimilarityWeights::ZERO).is_empty());

    // Copies and alternate recordings must be removed before looking for
    // peers. Repeated votes would change the top of the ranking.
    let mut expanded = tracks.clone();
    expanded.insert(10, tracks[&0]);
    expanded.insert(11, tracks[&1]);
    expanded.insert(21, tracks[&9]);
    let grouped = find_neighbors_by_work(&expanded, &0, 9, weights, |id| id % 10);
    assert_eq!(grouped, ranked);
    tracks.retain(|&id, _| id <= 5);
    assert_eq!(
        find_neighbors(&tracks, &0, 5, weights),
        find_similar(&tracks, &0, 5, weights)
    );
}

#[test]
fn neighborhood_ranking_has_a_fixed_window_and_stable_ties() {
    use sonorill::find_neighbors;
    let mut report = analyze(&tone(440.0));
    let weights = SimilarityWeights {
        energy: 1,
        ..SimilarityWeights::ZERO
    };
    let mut tracks = BTreeMap::from_iter((0..70).map(|id| (id, report.features().unwrap())));
    assert_eq!(
        find_neighbors(&tracks, &35, 80, weights),
        find_similar(&tracks, &35, 80, weights)
    );
    for (&id, features) in &mut tracks {
        report.metrics.energy = f64::from((id * 31) % 73) / 128.0;
        *features = report.features().unwrap();
    }
    let direct = find_similar(&tracks, &0, 80, weights);
    let ranked = find_neighbors(&tracks, &0, 80, weights);
    assert_eq!(direct[48..], ranked[48..]);
    let short: BTreeMap<_, _> = direct[..48]
        .iter()
        .map(|hit| (*hit.id, tracks[hit.id]))
        .chain([(0, tracks[&0])])
        .collect();
    assert_eq!(ranked[..48], find_neighbors(&short, &0, 48, weights));
    assert_eq!(ranked[..3], find_neighbors(&tracks, &0, 3, weights));
}

#[test]
fn a_varied_shortlist_keeps_the_closest_hit_and_the_original_scores() {
    use sonorill::{find_diverse, find_diverse_by_work};
    let mut report = analyze(&tone(440.0));
    let mut track = |energy| {
        report.metrics.energy = energy;
        report.features().unwrap()
    };
    let tracks = BTreeMap::from([
        (0, track(0.5)),
        (1, track(0.625)),
        (2, track(0.625)),
        (3, track(0.34375)),
        (4, track(0.34375)),
        (5, track(0.875)),
    ]);
    let weights = SimilarityWeights {
        energy: 1,
        ..SimilarityWeights::ZERO
    };
    let sorted = find_similar(&tracks, &0, 5, weights);
    let picks = find_diverse(&tracks, &0, usize::MAX, weights);
    assert_eq!(picks[0], sorted[0]);
    assert_eq!(
        picks.iter().map(|m| *m.id).collect::<Vec<_>>(),
        [1, 3, 2, 4, 5]
    );
    assert!(picks[1].similarity.score < picks[2].similarity.score);
    for hit in &picks {
        assert_eq!(
            Some(hit.similarity),
            tracks[&0].similarity(&tracks[hit.id], weights)
        );
    }
    for limit in 0..=5 {
        assert_eq!(find_diverse(&tracks, &0, limit, weights), picks[..limit]);
        assert_eq!(
            find_diverse_by_work(&tracks, &0, limit, weights, |k| k),
            picks[..limit]
        );
    }
    assert!(find_diverse(&tracks, &9, 5, weights).is_empty());
    assert!(find_diverse(&tracks, &0, 5, SimilarityWeights::ZERO).is_empty());
}

#[test]
fn diverse_selection_remembers_every_pick_and_groups_before_comparing() {
    use sonorill::find_diverse_by_work;
    let mut report = analyze(&tone(330.0));
    let mut track = |energy, pitch| {
        report.metrics.energy = energy;
        report.tonality.chroma = [0.0; 12];
        report.tonality.chroma[..2].copy_from_slice(&[pitch, 1.0 - pitch]);
        report.features().unwrap()
    };
    let tracks = BTreeMap::from([
        ("q1", track(0.5, 0.5)),
        ("q2", track(0.5, 0.5)),
        ("a1", track(0.75, 0.5)),
        ("a2", track(0.75, 0.5)),
        ("b1", track(0.75, 0.5)),
        ("c1", track(0.0, 0.5)),
        ("c2", track(0.5, 0.1875)),
        ("d1", track(0.21875, 0.5)),
    ]);
    let weights = SimilarityWeights {
        energy: 1,
        harmony: 1,
        ..SimilarityWeights::ZERO
    };
    let search = |limit| find_diverse_by_work(&tracks, &"q1", limit, weights, |id| &id[..1]);
    // d1 is the second pick. Another copy of a1 must still be penalized
    // after d1, and c2 must represent work c before selection starts.
    let result = search(99);
    assert_eq!(
        result.iter().map(|hit| *hit.id).collect::<Vec<_>>(),
        ["a1", "d1", "c2", "b1"]
    );
    assert_eq!(search(2), result[..2]);
    assert!(search(0).is_empty());
}

#[test]
fn unmeasured_overlap_cannot_penalize_a_diverse_pick() {
    use sonorill::find_diverse;
    let mut report = analyze(&tone(440.0));
    report.rhythm.bpm = Some(120.0);
    let query = report.features().unwrap();
    report.rhythm.bpm = None;
    let harmony = report.features().unwrap();
    report.tonality.chroma = [0.0; 12];
    let unavailable = report.features().unwrap();
    report.rhythm.bpm = Some(110.0);
    let tempo = report.features().unwrap();
    let weights = SimilarityWeights {
        tempo: 1,
        harmony: 1,
        ..SimilarityWeights::ZERO
    };
    assert!(harmony.similarity(&tempo, weights).is_none());
    let tracks = BTreeMap::from([
        (0, query),
        (1, harmony),
        (2, harmony),
        (3, tempo),
        (4, unavailable),
    ]);
    let result = find_diverse(&tracks, &0, 10, weights);
    assert_eq!(
        result.iter().map(|hit| *hit.id).collect::<Vec<_>>(),
        [1, 3, 2]
    );
}

fn two_registers(reverse: bool) -> Vec<f32> {
    let mut pcm = tone(220.0).repeat(32);
    pcm.extend(tone(330.0).repeat(32));
    if reverse {
        pcm.rotate_left(32 * 8000);
    }
    pcm
}

#[test]
fn pitch_contours_survive_gain_and_chunking_and_preserve_section_order() {
    let pcm = two_registers(false);
    let forward = analyze(&pcm).texture.pitch_contour.unwrap();
    let reverse = analyze(&two_registers(true)).texture.pitch_contour.unwrap();
    let mut scaled = Analyzer::new(8000, 1).unwrap();
    let quieter: Vec<_> = pcm.iter().map(|x| -x * 0.125).collect();
    for chunk in quieter.chunks(733) {
        scaled.process(chunk).unwrap();
    }
    assert_eq!(
        scaled.finish().unwrap().texture.pitch_contour,
        Some(forward)
    );
    assert_eq!(forward.similarity(&forward), 1.0);
    assert_eq!(forward.similarity(&reverse), 0.0);
    assert_eq!(reverse.similarity(&forward), 0.0);
}

#[test]
fn arrangement_follows_pitch_order_at_equal_tempo_duration_and_global_chroma() {
    let mut report = analyze(&two_registers(false));
    let seed = report.features().unwrap();
    let forward = report.texture.pitch_contour;
    report.texture.pitch_contour = analyze(&two_registers(true)).texture.pitch_contour;
    let reversed = report.features().unwrap();
    let weights = SimilarityWeights::ARRANGEMENT;
    let same = seed.similarity(&seed, weights).unwrap();
    let other = seed.similarity(&reversed, weights).unwrap();
    assert!(same.harmony > other.harmony);
    assert_eq!(Some(other), reversed.similarity(&seed, weights));
    assert_eq!(other.timbre, same.timbre);
    assert_eq!(other.structure, same.structure);
    let style = SimilarityWeights::STYLE;
    assert_eq!(
        seed.similarity(&seed, style).unwrap().score,
        seed.similarity(&reversed, style).unwrap().score
    );
    let catalog = BTreeMap::from([(0, seed), (1, reversed), (2, seed)]);
    assert_eq!(*find_similar(&catalog, &0, 1, weights)[0].id, 2);

    report.texture.pitch_contour = None;
    let missing = report.features().unwrap();
    assert_eq!(
        seed.similarity(&missing, weights).unwrap().harmony,
        same.harmony
    );
    report.texture.pitch_contour = forward;
    for seconds in [6, 16, 32, 48, 64] {
        report.frames = seconds * 8000;
        let hit = reversed
            .similarity(&report.features().unwrap(), weights)
            .unwrap();
        if seconds <= 32 {
            assert_eq!(hit.harmony, same.harmony);
        } else if seconds == 48 {
            assert!(other.harmony < hit.harmony && hit.harmony < same.harmony);
        } else {
            assert_eq!(hit.harmony, other.harmony);
        }
    }
}

#[test]
fn transposed_motion_counts_partly_and_only_for_long_enough_recordings() {
    let sequence = |step: f64| {
        let mut input = tone(220.0 * step).repeat(32);
        input.extend(tone(330.0 * step).repeat(32));
        analyze(&input)
    };
    let original = sequence(1.0);
    let mut transposed = sequence(2.0_f64.powf(2.0 / 12.0));
    let seed = original.features().unwrap();
    let candidate = transposed.features().unwrap();
    let weights = SimilarityWeights::ARRANGEMENT;
    let hit = seed.similarity(&candidate, weights).unwrap();
    assert_eq!(Some(hit), candidate.similarity(&seed, weights));
    let score = hit.harmony.unwrap();
    assert!((0.4..0.6).contains(&score), "{score}");
    assert!(score < seed.similarity(&seed, weights).unwrap().harmony.unwrap());

    transposed.frames = 32 * 8000;
    let clip = transposed.features().unwrap();
    let unshifted = seed.similarity(&clip, weights).unwrap().harmony.unwrap();
    assert!(unshifted < 0.05);
    transposed.frames = 64 * 8000;
    transposed.texture.pitch_contour = None;
    let missing = transposed.features().unwrap();
    assert_eq!(
        seed.similarity(&missing, weights).unwrap().harmony,
        Some(unshifted)
    );
}

#[test]
fn aligned_level_changes_tolerate_compression_but_duration_alone_is_not_a_match() {
    let mut report = analyze(&tone(220.0));
    let mut track = |seconds, depth: f64, reverse| {
        report.frames = seconds * 8_000_u64;
        report.metrics.contrast = depth;
        report.metrics.level_contour = std::array::from_fn(|i| {
            if (i < SECTIONS / 2) == reverse {
                1.0
            } else {
                1.0 - depth
            }
        });
        report.features().unwrap()
    };
    let query = track(80, 0.5, false);
    let compare = |candidate: TrackFeatures| {
        let w = SimilarityWeights::STYLE;
        let hit = query.similarity(&candidate, w).unwrap();
        assert_eq!(Some(hit), candidate.similarity(&query, w));
        assert!((0.0..=1.0).contains(&hit.structure));
        hit.structure
    };
    let compressed = compare(track(80, 0.25, false));
    let stretched = compare(track(120, 0.25, false));
    let opposite = compare(track(80, 0.25, true));
    assert!(compressed > stretched && stretched > opposite);
    assert_eq!(
        compare(track(80, 0.25, true)),
        compare(track(120, 0.25, true))
    );
    assert_eq!(
        compare(track(80, 0.0, false)),
        compare(track(120, 0.0, false))
    );
    assert_eq!(compare(query), 1.0);
}

#[test]
fn short_candidates_cannot_win_by_avoiding_large_temporal_penalties() {
    let mut report = analyze(&two_registers(false));
    report.metrics.energy = 0.8;
    report.metrics.contrast = 0.2;
    report.metrics.level_contour =
        std::array::from_fn(|i| if i < SECTIONS / 2 { 0.8 } else { 1.0 });
    let query = report.features().unwrap();
    report.metrics.level_contour.reverse();
    report.texture.pitch_contour = analyze(&two_registers(true)).texture.pitch_contour;
    let full = report.features().unwrap();
    report.frames = 6 * 8000;
    report.metrics.energy = 0.4;
    let clip = report.features().unwrap();
    let tracks = BTreeMap::from([(0, query), (1, clip), (2, full)]);
    let hits = find_similar(&tracks, &0, 2, SimilarityWeights::default());
    assert_eq!(*hits[0].id, 2);
    assert!(hits[0].similarity.score > hits[1].similarity.score);
}
