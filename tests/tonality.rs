use sonorill::{Analyzer, Key, Mode, PITCH_CLASSES, Tonality};
use std::f64::consts::TAU;
use std::process::Command;

fn pitch(note: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(note) - 69.0) / 12.0)
}

fn tones(rate: u32, frequencies: &[f64], frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let phase = TAU * i as f64 / f64::from(rate);
            let sample: f64 = frequencies.iter().map(|hz| (phase * hz).sin()).sum();
            (sample / frequencies.len() as f64) as f32
        })
        .collect()
}

fn analyze(rate: u32, samples: &[f32]) -> Tonality {
    let mut analyzer = Analyzer::new(rate, 1).unwrap();
    analyzer.process(samples).unwrap();
    analyzer.finish().unwrap().tonality
}

#[test]
fn pitch_classes_start_at_c_and_fold_octaves() {
    assert_eq!(
        PITCH_CLASSES,
        [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"
        ]
    );
    for frequency in [55.0, 110.0, 220.0, 440.0, 880.0, 1760.0, 3520.0] {
        let t = analyze(44_100, &tones(44_100, &[frequency], 14_700));
        assert!(t.chroma[9] > 0.98, "{frequency} Hz: {t:?}");
        assert!(t.key.is_none());
        assert_eq!(t.confidence, 0.0);
    }
}

#[test]
fn transposing_a_progression_moves_the_key_through_all_24_candidates() {
    for (i, tonic) in PITCH_CLASSES.iter().enumerate() {
        let root = 48 + i as u8;
        for (third, mode) in [(4, Mode::Major), (3, Mode::Minor)] {
            let home = [root, root + third, root + 7];
            let subdominant = [root + 5, root + 5 + third, root + 12];
            let dominant = [root + 7, root + 11, root + 14];
            let mut analyzer = Analyzer::new(11_025, 1).unwrap();
            for chord in [home, subdominant, dominant, home] {
                analyzer
                    .process(&tones(11_025, &chord.map(pitch), 3675))
                    .unwrap();
            }
            let t = analyzer.finish().unwrap().tonality;
            assert_eq!(t.key, Some(Key { tonic, mode }), "{t:?}");
            assert!((0.0..=1.0).contains(&t.confidence) && t.confidence > 0.0);
            assert!(t.chroma.iter().all(|&x| (0.0..=1.0).contains(&x)));
            assert!((t.chroma.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn low_triads_are_resolved_at_high_sample_rates() {
    for rate in [8_000, 22_050, 44_100, 48_000, 96_000, 192_000] {
        let samples = tones(rate, &[48, 51, 55].map(pitch), rate as usize / 3);
        let t = analyze(rate, &samples);
        for i in [0, 3, 7] {
            assert!((t.chroma[i] - 1.0 / 3.0).abs() < 0.04, "{rate} Hz: {t:?}");
        }
        assert_eq!(
            t.key,
            Some(Key {
                tonic: "C",
                mode: Mode::Minor
            })
        );
    }
}

#[test]
fn gain_split_frames_and_opposite_polarities_preserve_key_and_chroma() {
    let samples = tones(48_000, &[54, 57, 61].map(pitch), 24_039);
    let reference = analyze(48_000, &samples);
    assert_eq!(reference.key.unwrap().to_string(), "F# minor");
    let stereo: Vec<_> = samples.iter().flat_map(|x| [x / 8.0, -x / 8.0]).collect();
    let mut analyzer = Analyzer::new(48_000, 2).unwrap();
    for chunk in stereo.chunks(137) {
        analyzer.process(chunk).unwrap();
    }
    let t = analyzer.finish().unwrap().tonality;
    assert_eq!(t.key, reference.key);
    for (a, b) in t.chroma.iter().zip(reference.chroma) {
        assert!((a - b).abs() < 1e-12);
    }
}

#[test]
fn silence_impulses_and_out_of_band_tones_have_no_chroma() {
    let mut impulse = vec![0.0; 48_000];
    assert_eq!(analyze(48_000, &impulse), Tonality::default());
    impulse[13_299] = 1.0;
    assert_eq!(analyze(48_000, &impulse), Tonality::default());

    // Without anti-aliasing 11,560 Hz folds to 440 Hz at the 12 kHz pitch rate.
    let samples = tones(48_000, &[11_560.0], 48_000);
    let mut analyzer = Analyzer::new(48_000, 1).unwrap();
    analyzer.process(&samples).unwrap();
    let report = analyzer.finish().unwrap();
    assert_eq!(report.tonality, Tonality::default());
    assert!((report.spectrum.dominant_hz.unwrap() - 11_560.0).abs() < 6.0);
}

#[test]
fn short_or_ambiguous_input_keeps_the_chroma_but_has_no_key() {
    let all_notes: Vec<_> = (60..72).map(pitch).collect();
    for samples in [
        tones(48_000, &[60, 64, 67].map(pitch), 4_800),
        tones(48_000, &[60, 67].map(pitch), 24_000),
        tones(48_000, &[60, 64, 68].map(pitch), 24_000),
        tones(48_000, &all_notes, 24_000),
    ] {
        let t = analyze(48_000, &samples);
        assert!((t.chroma.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(t.key.is_none(), "{t:?}");
        assert_eq!(t.confidence, 0.0);
    }
}

#[test]
fn key_demo_exposes_labeled_chroma_and_a_readable_key() {
    let output = Command::new(env!("CARGO_BIN_EXE_sonorill"))
        .arg("--demo-key")
        .output()
        .unwrap();
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains("\"key\": \"C major\","));
    assert!(json.contains("\"chroma_labels\": [\"C\", \"C#\", \"D\","));
    assert!(json.contains("\"chroma\": ["));
    assert!(json.contains("\"key_confidence\": "));
}

fn with_overtones(notes: &[(u8, f64)], tuning: f64) -> Vec<f32> {
    (0..5_512)
        .map(|i| {
            let t = TAU * f64::from(i) / 11_025.0;
            let mut sample = 0.0;
            for &(note, gain) in notes {
                let angle = t * pitch(note) * tuning / 440.0;
                for (k, level) in [1.0, 0.75, 0.65, 0.5, 0.5].into_iter().enumerate() {
                    sample += gain * level * (angle * (k + 1) as f64).sin();
                }
            }
            (sample / 12.0) as f32
        })
        .collect()
}

#[test]
fn harmonics_of_one_note_cannot_supply_a_major_triad() {
    for note in [45, 48, 55, 62] {
        let t = analyze(11_025, &with_overtones(&[(note, 1.0)], 440.0));
        assert!(t.chroma[note as usize % 12] > 0.9, "{t:?}");
        assert!(t.key.is_none());
    }
}

#[test]
fn a_quiet_third_and_a_wide_fifth_survive_harmonic_filtering() {
    for (third, mode) in [(4, Mode::Major), (3, Mode::Minor)] {
        let notes = [(48, 1.0), (48 + third, 0.5), (55, 1.0)];
        for tuning in [435.0, 440.0, 445.0] {
            let t = analyze(11_025, &with_overtones(&notes, tuning));
            assert_eq!(t.key, Some(Key { tonic: "C", mode }), "{t:?}");
        }
        // The twelfth is close to the third harmonic, but here it is a
        // separate note at full strength.
        let wide = [48, 48 + third, 67].map(pitch);
        let t = analyze(11_025, &tones(11_025, &wide, 5_512));
        assert!(t.chroma[7] > 0.25, "{t:?}");
        assert_eq!(t.key, Some(Key { tonic: "C", mode }), "{t:?}");
    }
}

#[test]
fn an_augmented_triad_with_unequal_levels_remains_ambiguous() {
    let samples = with_overtones(&[(48, 1.0), (52, 0.5), (56, 1.0)], 440.0);
    let t = analyze(11_025, &samples);
    assert!(t.key.is_none(), "{t:?}");
    assert!(t.chroma[0] + t.chroma[4] + t.chroma[8] > 0.95);
}

#[test]
fn pooled_chroma_normalizes_extreme_scales_and_rejects_bad_bins() {
    assert_eq!(Tonality::from_chroma([0.0; 12]), Some(Tonality::default()));
    for invalid in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bins = [1.0; 12];
        bins[11] = invalid;
        assert!(Tonality::from_chroma(bins).is_none());
    }
    for gain in [f64::from_bits(1), 1.0, f64::MAX] {
        let mut bins = [0.0; 12];
        for note in [2, 5, 9] {
            bins[note] = gain;
        }
        let result = Tonality::from_chroma(bins).unwrap();
        assert_eq!(result.key.unwrap().to_string(), "D minor");
        assert!((result.chroma[2] - 1.0 / 3.0).abs() < 1e-12);
        assert!(result.confidence > 0.0 && result.confidence <= 1.0);
    }
}

#[test]
fn combining_incomplete_excerpts_can_resolve_a_key_but_ties_stay_unknown() {
    let mut left = [0.0; 12];
    let mut right = [0.0; 12];
    left[0] = 1.0;
    left[7] = 1.0;
    right[4] = 1.0;
    right[7] = 1.0;
    for bins in [left, right] {
        assert!(Tonality::from_chroma(bins).unwrap().key.is_none());
    }
    let combined = std::array::from_fn(|i| left[i] + right[i]);
    let result = Tonality::from_chroma(combined).unwrap();
    assert_eq!(result.key.unwrap().to_string(), "C major");

    for mut bins in [
        [1.0; 12],
        [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.],
        [1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0.],
    ] {
        for _ in 0..12 {
            let report = Tonality::from_chroma(bins).unwrap();
            assert!(report.key.is_none(), "{report:?}");
            assert_eq!(report.confidence, 0.0);
            bins.rotate_right(1);
        }
    }
}

#[test]
fn a_quiet_unrelated_chord_at_either_end_does_not_change_the_key() {
    let rate = 11_025;
    for (third, mode) in [(4, Mode::Major), (3, Mode::Minor)] {
        let root = 55;
        let chord = tones(rate, &[root, root + third, root + 7].map(pitch), 11_025);
        let mut quiet = tones(rate, &[48, 52, 55].map(pitch), 33_075);
        for x in &mut quiet {
            *x /= 64.0;
        }
        for parts in [[&chord, &quiet], [&quiet, &chord]] {
            let samples: Vec<_> = parts.into_iter().flatten().copied().collect();
            let t = analyze(rate, &samples);
            assert_eq!(t.key, Some(Key { tonic: "G", mode }), "{t:?}");
        }
    }
}

#[test]
fn rotating_dense_chroma_transposes_the_key_without_changing_confidence() {
    for (mode, mut bins) in [
        (
            Mode::Major,
            [9., 2., 5., 2., 6., 5., 2., 7., 2., 5., 2., 4.],
        ),
        (
            Mode::Minor,
            [9., 2., 5., 6., 2., 5., 2., 7., 4., 2., 4., 3.],
        ),
    ] {
        let confidence = Tonality::from_chroma(bins).unwrap().confidence;
        for tonic in PITCH_CLASSES {
            let result = Tonality::from_chroma(bins).unwrap();
            assert_eq!(result.key, Some(Key { tonic, mode }));
            assert!((result.confidence - confidence).abs() < 1e-12);
            bins.rotate_right(1);
        }
    }
}

#[test]
fn key_check_partitions_budget_without_overlap_or_rounding_loss() {
    use sonorill::KeyCheck;
    for (length, budget) in [(0, 0), (100, 3), (11, 6), (u64::MAX, u64::MAX)] {
        assert!(KeyCheck::ranges(length, budget).is_none());
    }
    for budget in (4..32).chain([u64::MAX / 2, u64::MAX / 2 - 63]) {
        for extra in [0, 1, 2, 15, 100, u64::MAX] {
            let frames = (2 * budget).saturating_add(extra);
            let ranges = KeyCheck::ranges(frames, budget).unwrap();
            for set in &ranges {
                assert!(set.iter().all(|s| !s.is_empty() && s.end <= frames));
                assert!(set.windows(2).all(|s| s[0].end <= s[1].start));
                assert_eq!(set.iter().map(|s| s.end - s.start).sum::<u64>(), budget);
            }
            let mut spans: Vec<_> = ranges.iter().flatten().collect();
            spans.sort_by_key(|r| r.start);
            assert!(spans.windows(2).all(|s| s[0].end <= s[1].start));
        }
    }
}

fn cadence_pair(rate: u32, major: u8, close_minor: bool) -> Vec<f32> {
    // Both orders contain the same four triads. Only the final V–I or
    // V–i movement indicates which member of the relative pair closes it.
    let mut chords = [
        [major - 3, major, major + 4],
        [major - 8, major - 4, major - 1],
        [major - 5, major - 1, major + 2],
        [major, major + 4, major + 7],
    ];
    if close_minor {
        chords.reverse();
    }
    let mut samples = Vec::new();
    for notes in chords {
        let mut chord = tones(rate, &notes.map(pitch), 2 * rate as usize);
        for (i, sample) in chord.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            *sample *= (10.0 * t.min(2.0 - t)).min(1.0);
        }
        samples.extend(chord);
    }
    samples
}

#[test]
fn relative_keys_follow_the_closing_cadence_in_every_transposition() {
    for (i, tonic) in PITCH_CLASSES.iter().enumerate() {
        for (minor, offset, mode) in [(false, 0, Mode::Major), (true, 9, Mode::Minor)] {
            let audio = cadence_pair(11_025, 48 + i as u8, minor);
            let t = analyze(11_025, &audio);
            assert_eq!(
                t.key,
                Some(Key {
                    tonic: PITCH_CLASSES[(i + offset) % 12],
                    mode
                }),
                "{tonic} major, close_minor={minor}: {t:?}"
            );
            assert!(t.confidence > 0.0 && t.confidence <= 1.0);
        }
    }
}

#[test]
fn ending_evidence_respects_clock_gain_channel_polarity_and_chunk_boundaries() {
    for rate in [8_000, 11_025, 44_100, 48_000] {
        for minor in [false, true] {
            let audio = cadence_pair(rate, 48, minor);
            let mut stereo = Analyzer::new(rate, 2).unwrap();
            let interleaved: Vec<_> = audio.iter().flat_map(|v| [*v / 8.0, -*v / 8.0]).collect();
            for part in interleaved.chunks(317) {
                stereo.process(part).unwrap();
            }
            stereo.process(&vec![0.0; 2 * rate as usize]).unwrap();
            let t = stereo.finish().unwrap().tonality;
            let expected = if minor { "A minor" } else { "C major" };
            assert_eq!(
                t.key.map(|k| k.to_string()).as_deref(),
                Some(expected),
                "{rate} Hz"
            );
        }
    }
}

fn short_example(notes: &[&[u8]]) -> Tonality {
    let rate = 11_025;
    let mut analyzer = Analyzer::new(rate, 1).unwrap();
    for chord in notes {
        let hz: Vec<_> = chord.iter().copied().map(pitch).collect();
        let mut clip = tones(rate, &hz, rate as usize * 3 / 4);
        let frames = clip.len();
        for (j, sample) in clip.iter_mut().enumerate() {
            let t = j.min(frames - j) as f32 / rate as f32;
            *sample *= (16.0 * t).min(1.0) * 0.3 * chord.len() as f32;
        }
        analyzer.process(&clip).unwrap();
    }
    analyzer.finish().unwrap().tonality
}

#[test]
fn repeated_minor_tonic_pairs_outweigh_a_passing_pair_from_the_relative_major() {
    // Both A–C and A–E support A minor despite a simultaneous E–G
    // and a late G. Check the same balance in all twelve rotations.
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let a = 48 + i as u8;
        let (c, e, g) = (a + 3, a + 7, a + 10);
        let t = short_example(&[&[a, c], &[e, g], &[a, e], &[g], &[a, c], &[e]]);
        assert_eq!(
            t.key,
            Some(Key {
                tonic,
                mode: Mode::Minor
            }),
            "{tonic} minor: {t:?}"
        );
    }
}

#[test]
fn short_excerpts_distinguish_simultaneous_notes_from_the_same_notes_apart() {
    // The two fixtures use the same note counts, durations and ending.
    // Only the grouping changes. In C / Am, E–G sounds together in the
    // first, D–F in the second. These are regression probes for partial
    // chords, not independent labels for arbitrary musical phrases.
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let c = 48 + i as u8;
        let (a, b, d, e, f, g) = (c - 3, c - 1, c + 2, c + 4, c + 5, c + 7);
        let major: [&[u8]; 6] = [&[a], &[e, g], &[d], &[f], &[b], &[c, e]];
        let minor: [&[u8]; 6] = [&[a], &[d, f], &[e], &[g], &[b], &[c, e]];
        for (notes, mode, root) in [
            (major, Mode::Major, tonic),
            (minor, Mode::Minor, PITCH_CLASSES[(i + 9) % 12]),
        ] {
            let t = short_example(&notes);
            assert_eq!(t.key, Some(Key { tonic: root, mode }), "{t:?}");
        }
    }
}

#[test]
fn loops_distinguish_relative_keys_with_the_same_four_pitch_classes() {
    // Moving the sixth of a major chord below its root makes a minor
    // seventh chord. Keep the same four pitch classes in every pair.
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let c = 48 + i as u8;
        for (notes, tonic, mode) in [
            ([c, c + 4, c + 7, c + 9], tonic, Mode::Major),
            (
                [c - 3, c, c + 4, c + 7],
                PITCH_CLASSES[(i + 9) % 12],
                Mode::Minor,
            ),
        ] {
            let mut pcm = loop_tones(&notes, 11_025);
            let t = Tonality::from_loop(11_025, 1, &pcm).unwrap();
            assert_eq!(t.key, Some(Key { tonic, mode }), "{t:?}");
            assert!((0.0..=1.0).contains(&t.confidence));
            pcm.rotate_left(3_157);
            assert_eq!(Tonality::from_loop(11_025, 1, &pcm).unwrap(), t);
        }
    }
}

fn loop_tones(notes: &[u8], frames: usize) -> Vec<f32> {
    let hz: Vec<_> = notes.iter().copied().map(pitch).collect();
    let mut pcm = tones(11_025, &hz, frames);
    for (i, x) in pcm.iter_mut().enumerate() {
        let ramp = i.min(frames - 1 - i) as f32 / 110.25;
        *x *= ramp.min(1.0);
    }
    pcm
}

#[test]
fn the_bass_grounds_extended_chords_in_spite_of_a_prominent_upper_triad() {
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        for (notes, mode) in [
            ([0, 4, 7, 10, 21], Mode::Major),
            ([0, 3, 7, 9, 14], Mode::Minor),
        ] {
            let mut pcm = loop_tones(&notes.map(|n| 48 + i as u8 + n), 11_025);
            let original = Tonality::from_loop(11_025, 1, &pcm).unwrap();
            assert_eq!(original.key, Some(Key { tonic, mode }), "{original:?}");
            pcm.rotate_left(4_737);
            assert_eq!(Tonality::from_loop(11_025, 1, &pcm).unwrap(), original);
        }
    }
}

#[test]
fn parallel_loop_keys_keep_their_mode_across_transpositions_and_cuts() {
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let c = 48 + i as u8;
        // Keep the root and fifth fixed. Include the major third in a
        // dominant seventh chord, then a minor third over the same bass.
        for (third, mode) in [(4, Mode::Major), (3, Mode::Minor)] {
            let mut pcm = loop_tones(&[c, c + third, c + 7, c + 10], 11_025);
            pcm.extend(loop_tones(&[c, c + third, c + 7], 11_025));
            let result = Tonality::from_loop(11_025, 1, &pcm).unwrap();
            assert_eq!(result.key, Some(Key { tonic, mode }), "{result:?}");
            pcm.rotate_left(7_013);
            assert_eq!(Tonality::from_loop(11_025, 1, &pcm).unwrap(), result);
        }
    }
}

#[test]
fn an_exposed_third_outweighs_a_conflicting_sixth_in_a_loop() {
    for (third, sixth, mode) in [(3, 9, Mode::Minor), (4, 8, Mode::Major)] {
        let mut pcm = loop_tones(&[48, 55], 7_350);
        pcm.extend(loop_tones(&[48 + third, 48], 3_675));
        pcm.extend(loop_tones(&[48 + sixth, 48], 3_675));
        let key = Some(Key { tonic: "C", mode });
        for gain in [1.0, 0.125] {
            let samples: Vec<_> = pcm.iter().map(|s| s * gain).collect();
            let result = Tonality::from_loop(11_025, 1, &samples).unwrap();
            assert_eq!(result.key, key, "{result:?}");
        }
    }
}

#[test]
fn pentatonic_loops_follow_the_repeated_tonic_in_both_modes() {
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        for (offsets, mode) in [
            ([0, 2, 4, 7, 9, 0], Mode::Major),
            ([0, 3, 5, 7, 10, 0], Mode::Minor),
        ] {
            let mut pcm: Vec<_> = offsets
                .into_iter()
                .flat_map(|n| loop_tones(&[48 + i as u8 + n], 3_675))
                .collect();
            let t = Tonality::from_loop(11_025, 1, &pcm).unwrap();
            assert_eq!(t.key, Some(Key { tonic, mode }), "{t:?}");
            pcm.rotate_left(6_251);
            assert_eq!(Tonality::from_loop(11_025, 1, &pcm).unwrap(), t);
        }
    }
}

#[test]
fn full_scale_loops_consider_the_supporting_chords_when_tonics_tie() {
    // In the major example the two relative tonics occupy one bass
    // note each. IV and V help distinguish them. Check minor as well.
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        for (chords, mode) in [
            (
                [[0, 4, 7], [-5, -1, 2], [-3, 0, 4], [-7, -3, 0]],
                Mode::Major,
            ),
            (
                [[0, 3, 7], [-5, -2, 2], [-4, 0, 3], [-7, -4, 0]],
                Mode::Minor,
            ),
        ] {
            let mut pcm: Vec<_> = chords
                .into_iter()
                .flat_map(|chord| loop_tones(&chord.map(|n| (48 + i as i32 + n) as u8), 5_512))
                .collect();
            let t = Tonality::from_loop(11_025, 1, &pcm).unwrap();
            assert_eq!(t.key, Some(Key { tonic, mode }), "{t:?}");
            pcm.rotate_left(11_024);
            assert_eq!(Tonality::from_loop(11_025, 1, &pcm).unwrap(), t);
        }
    }
}

#[test]
fn loop_profiles_keep_public_chroma_and_reject_ambiguous_voicings() {
    for notes in [&[48, 55][..], &[48, 50, 55], &[48, 51, 54, 57]] {
        let mut pcm = loop_tones(notes, 11_025);
        // A unique peak at frame zero keeps both analysis grids aligned.
        pcm[0] = 1.0;
        let t = Tonality::from_loop(11_025, 1, &pcm).unwrap();
        assert_eq!(t.chroma, analyze(11_025, &pcm).chroma);
        assert_eq!(t.key, None);
        assert_eq!(t.confidence, 0.0);
    }
}

#[test]
fn loop_tonality_is_identical_at_arbitrary_stereo_seams_with_tied_peaks() {
    let rate = 44_100;
    let mut pcm: Vec<_> = tones(rate, &[57, 60, 64].map(pitch), 24_731)
        .into_iter()
        .flat_map(|x| [x, -x])
        .collect();
    for frame in [0, 1, 5678, 5679, 24730] {
        pcm[2 * frame..2 * frame + 2].copy_from_slice(&[1.0, -1.0]);
    }
    let expected = Tonality::from_loop(rate, 2, &pcm).unwrap();
    assert_eq!(expected.key.unwrap().to_string(), "A minor");
    for shift in [1, 2, 512, 5_678, 12_363, 24_730] {
        pcm.rotate_left(shift * 2);
        assert_eq!(Tonality::from_loop(rate, 2, &pcm).unwrap(), expected);
    }
}

#[test]
fn loop_boundaries_preserve_pcm_validation_and_abstention() {
    use sonorill::Error;
    for (rate, channels) in [(0, 1), (8000, 0), (8000, 33)] {
        assert!(matches!(
            Tonality::from_loop(rate, channels, &[]),
            Err(Error::InvalidFormat)
        ));
    }
    assert!(matches!(
        Tonality::from_loop(8000, 2, &[]),
        Err(Error::EmptyInput)
    ));
    assert!(matches!(
        Tonality::from_loop(8000, 2, &[0.0]),
        Err(Error::PartialFrame)
    ));
    for nan in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            Tonality::from_loop(8000, 1, &[0.0, nan]),
            Err(Error::NonFiniteSample)
        ));
    }
    assert_eq!(
        Tonality::from_loop(8000, 1, &[0.0; 8000]).unwrap(),
        Tonality::default()
    );
    let short = tones(8000, &[48, 52, 55].map(pitch), 1599);
    assert!(Tonality::from_loop(8000, 1, &short).unwrap().key.is_none());
}

#[test]
fn the_quiet_third_of_a_short_chord_survives_different_excerpt_starts() {
    // At the peak floor, the measured third can disappear if it is
    // divided unevenly between adjacent FFT windows.
    for rate in [8_000, 44_100] {
        for (third, mode) in [(3, Mode::Minor), (4, Mode::Major)] {
            let n = rate as usize * 4 / 5;
            let mut cycle = tones(rate, &[57, 64].map(pitch), n);
            for (x, y) in cycle.iter_mut().zip(tones(rate, &[pitch(57 + third)], n)) {
                *x = 0.8 * (*x + y * 0.23 * 0.5);
            }
            let repeated = cycle.repeat(2);
            for start in [0, 125, n / 3, 2 * n / 3, n / 2] {
                let t = analyze(rate, &repeated[start..start + n]);
                assert_eq!(
                    t.key,
                    Some(Key { tonic: "A", mode }),
                    "{rate}/{start}: {t:?}"
                );
            }
        }
    }
}

#[test]
fn one_brief_third_survives_a_longer_borrowed_sixth_and_a_flat_seventh() {
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let root = 48 + i as u8;
        for (third, sixth, mode) in [(4, 8, Mode::Major), (3, 9, Mode::Minor)] {
            let chord = |interval: u8, beats: usize| {
                loop_tones(&[root, root + 7, root + interval], 3_675 * beats)
            };
            let mut pcm = chord(third, 1);
            pcm.extend(chord(sixth, 2));
            pcm.extend(chord(2, 2));
            pcm.extend(chord(10, 1));
            let expected = Some(Key { tonic, mode });
            for gain in [1.0, 0.125] {
                let mut samples: Vec<_> = pcm.iter().map(|x| x * gain).collect();
                let result = Tonality::from_loop(11_025, 1, &samples).unwrap();
                assert_eq!(result.key, expected, "{result:?}");
                samples.rotate_left(2_617);
                assert_eq!(Tonality::from_loop(11_025, 1, &samples).unwrap(), result);
            }
        }
    }
}

#[test]
fn a_brief_third_without_its_fifth_can_outweigh_a_flat_seventh() {
    for (index, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let root = 48 + index as u8;
        for (third, mode) in [(4, Mode::Major), (3, Mode::Minor)] {
            // Only the third changes. Neither loop sounds the third and
            // the fifth together. Both retain the flat sixth and seventh.
            let pair = [root, root + 7];
            let mut pcm = loop_tones(&pair, 7_350);
            pcm.extend(loop_tones(&[root, root + third], 3_675));
            for (step, frames) in [(8, 1_837), (2, 3_675), (10, 7_350), (5, 7_350)] {
                pcm.extend(loop_tones(&[root, root + 7, root + step], frames));
            }
            pcm.extend(loop_tones(&pair, 14_700));
            let expected = Some(Key { tonic, mode });
            for gain in [1.0, 0.125] {
                let mut samples: Vec<_> = pcm.iter().map(|x| x * gain).collect();
                let result = Tonality::from_loop(11_025, 1, &samples).unwrap();
                assert_eq!(result.key, expected, "{result:?}");
                samples.rotate_left(8_001);
                assert_eq!(Tonality::from_loop(11_025, 1, &samples).unwrap(), result);
            }
        }
    }
}
