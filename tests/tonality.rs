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
