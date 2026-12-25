use sonorill::{Analyzer, Rhythm};
use std::f64::consts::TAU;
use std::process::Command;

fn analyze(rate: u32, samples: &[f32]) -> Rhythm {
    let mut analyzer = Analyzer::new(rate, 1).unwrap();
    analyzer.process(samples).unwrap();
    analyzer.finish().unwrap().rhythm
}

fn impulses(frames: &[u64]) -> Vec<f32> {
    let mut audio = vec![0.0; *frames.last().unwrap() as usize + 1];
    for &frame in frames {
        audio[frame as usize] = 0.8;
    }
    audio
}

#[test]
fn click_tracks_recover_tempo_and_positions_including_partial_tail() {
    for (rate, bpm) in [
        (8_000, 40.0),
        (11_025, 85.0),
        (44_100, 123.4),
        (16_000, 170.0),
        (48_000, 240.0),
    ] {
        let expected: Vec<u64> = (0..12)
            .map(|i| 137 + (f64::from(rate) * 60.0 * f64::from(i) / bpm).round() as u64)
            .collect();
        let rhythm = analyze(rate, &impulses(&expected));
        assert!((rhythm.bpm.unwrap() - bpm).abs() < 0.02, "{rhythm:?}");
        assert!((0.7..=1.0).contains(&rhythm.confidence));
        assert_eq!(rhythm.beat_frames, expected);
    }
}

#[test]
fn split_frames_and_opposite_polarity_do_not_change_beat_times() {
    let expected: Vec<_> = (0..10).map(|i| 123 + i * 4_000).collect();
    let stereo: Vec<_> = impulses(&expected)
        .into_iter()
        .flat_map(|s| [s, -s])
        .collect();
    let mut reference = Analyzer::new(8_000, 2).unwrap();
    reference.process(&stereo).unwrap();
    let reference = reference.finish().unwrap().rhythm;
    assert_eq!(reference.bpm, Some(120.0));
    assert_eq!(reference.beat_frames, expected);
    for size in [1, 73, 160, 4097] {
        let mut analyzer = Analyzer::new(8_000, 2).unwrap();
        for block in stereo.chunks(size) {
            analyzer.process(block).unwrap();
        }
        assert_eq!(analyzer.finish().unwrap().rhythm, reference);
    }
}

#[test]
fn stays_on_the_main_pulse_across_weak_subdivisions() {
    let frames: Vec<_> = (0..24).map(|i| 500 + i * 4_800).collect();
    let mut audio = impulses(&frames);
    for &frame in &frames[1..] {
        audio[frame as usize - 2_400] = 0.2;
    }
    let rhythm = analyze(8_000, &audio);
    assert_eq!(rhythm.bpm, Some(100.0));
    assert_eq!(rhythm.beat_frames, frames);
}

#[test]
fn measured_beats_follow_jitter_and_skip_missing_hits_and_long_rests() {
    let frames: Vec<_> = (0..28)
        .filter(|i| !matches!(i, 4 | 10..=16))
        .map(|i| 4_000 * i + [10, 78, 48, 34][i as usize % 4])
        .collect();
    let rhythm = analyze(8_000, &impulses(&frames));
    assert!((rhythm.bpm.unwrap() - 120.0).abs() < 0.4);
    assert_eq!(rhythm.beat_frames, frames);
}

#[test]
fn alternating_drums_remain_a_single_pulse_over_a_sustained_tone() {
    let rate = 11_025;
    let time = |i: usize| (i as f64 * 60.0 * f64::from(rate) / 140.0).round() as usize + 1_440;
    let mut audio: Vec<_> = (0..time(24))
        .map(|i| (0.08 * (TAU * 260.0 * i as f64 / f64::from(rate)).sin()) as f32)
        .collect();
    for i in 0..24 {
        let (freq, level) = if i % 2 == 0 {
            (70.0, 0.6)
        } else {
            (1_800.0, 0.34)
        };
        for j in 0..1_100 {
            let t = j as f64 / f64::from(rate);
            audio[time(i) + j] += (level * (TAU * freq * t).sin() * (-38.0 * t).exp()) as f32;
        }
    }
    let rhythm = analyze(rate, &audio);
    assert!((rhythm.bpm.unwrap() - 140.0).abs() < 0.3, "{rhythm:?}");
    assert_eq!(rhythm.beat_frames.len(), 24);
    for (i, &beat) in rhythm.beat_frames.iter().enumerate() {
        assert!((beat as usize).abs_diff(time(i)) < rate as usize / 50);
    }
}

#[test]
fn silence_steady_tones_and_insufficient_or_irregular_hits_have_no_tempo() {
    let rate = 8_000;
    for frequency in [0.0, 2.0, 20.0, 440.0, 3_998.0] {
        let audio: Vec<_> = (0..rate * 4)
            .map(|i| (TAU * frequency * f64::from(i) / f64::from(rate)).sin() as f32)
            .collect();
        assert_eq!(analyze(rate, &audio), Rhythm::default(), "{frequency} Hz");
    }
    for frames in [
        &[0, 4000, 8000][..],
        &[0, 2310, 12500, 14000, 20560, 24700, 27940],
    ] {
        assert_eq!(analyze(rate, &impulses(frames)), Rhythm::default());
    }
}

#[test]
fn cli_distinguishes_rhythmic_and_tonal_demos() {
    let cli = |arg| {
        let out = Command::new(env!("CARGO_BIN_EXE_sonorill"))
            .arg(arg)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap()
    };
    let beats = cli("--demo-beats");
    assert!(beats.contains("\"bpm\": 120,"));
    assert!(beats.contains("\"beat_frames\": [12000, 36000, 60000,"));
    let tone = cli("--demo");
    assert!(tone.contains("\"bpm\": null,"));
    assert!(tone.contains("\"tempo_confidence\": 0,"));
    assert!(tone.contains("\"beat_frames\": [],"));
}

#[test]
fn four_attacks_at_tempo_limits_keep_the_last_pcm_frame() {
    for (rate, bpm) in [(8_000, 40), (44_100, 240), (192_000, 240)] {
        let step = u64::from(rate) * 60 / bpm;
        let frames = [37, 37 + step, 37 + 2 * step, 37 + 3 * step];
        let rhythm = analyze(rate, &impulses(&frames));
        assert_eq!(rhythm.beat_frames, frames);
        assert_eq!(rhythm.bpm, Some(bpm as f64));
    }
}

#[test]
fn clipped_pickups_and_subdivisions_do_not_anchor_the_beat_phase() {
    for (step, bpm) in [(4_000, 120.0), (4_800, 100.0), (6_000, 80.0)] {
        let frames = [2_000, 2_000 + step, 2_000 + 2 * step, 2_000 + 3 * step];
        let mut audio = impulses(&frames);
        audio[0] = 0.9;
        for start in &frames[..2] {
            audio[(start + step / 2) as usize] = 0.32;
        }
        audio.extend([0.0; 1_300]);
        let rhythm = analyze(8_000, &audio);
        assert_eq!(rhythm.bpm, Some(bpm), "{rhythm:?}");
        assert_eq!(rhythm.beat_frames, frames);
    }
}

#[test]
fn a_cut_through_a_held_chord_is_not_an_extra_beat() {
    for (rate, bpm) in [(8_000, 90), (44_100, 167), (48_000, 120)] {
        let step = (60.0 * f64::from(rate) / f64::from(bpm)).round() as usize;
        let mut audio = Vec::new();
        for root in [60, 65, 67, 60] {
            let frequencies = [root, root + 4, root + 7]
                .map(|note| 440.0 * 2.0_f64.powf(f64::from(note - 69) / 12.0));
            audio.extend((0..step).map(|i| {
                let t = i as f64 / f64::from(rate);
                (frequencies
                    .iter()
                    .map(|hz| (TAU * hz * t).sin())
                    .sum::<f64>()
                    / 3.0) as f32
            }));
        }
        assert_eq!(analyze(rate, &audio[..3 * step]), Rhythm::default());
        let rhythm = analyze(rate, &audio);
        assert!(
            (rhythm.bpm.unwrap() / f64::from(bpm) - 1.0).abs() < 0.04,
            "{rhythm:?}"
        );
        assert_eq!(rhythm.beat_frames.len(), 4, "{rhythm:?}");
        for (i, &beat) in rhythm.beat_frames.iter().enumerate() {
            assert!((beat as usize).abs_diff(i * step) < rate as usize / 40);
        }
    }
}

#[test]
fn a_real_last_sample_attack_survives_a_sustained_background() {
    for rate in [16_000, 44_100, 48_000, 96_000] {
        let step = u64::from(rate) / 2;
        let frames = [0, step, 2 * step, 3 * step];
        let mut audio = impulses(&frames);
        for (i, s) in audio.iter_mut().enumerate() {
            *s += (0.10 * (TAU * 220.0 * i as f64 / f64::from(rate)).sin()) as f32;
        }
        let rhythm = analyze(rate, &audio);
        assert_eq!(rhythm.beat_frames, frames, "{rate}");
        assert_eq!(rhythm.bpm, Some(120.0));
    }
}

#[test]
fn fading_in_a_low_tone_does_not_create_a_pulse() {
    for (rate, hz) in [(8_000, 20.0), (11_025, 55.0), (48_000, 65.4)] {
        let audio: Vec<_> = (0..4 * rate)
            .map(|i| {
                let t = f64::from(i) / f64::from(rate);
                let value = (TAU * hz * t).sin() * (2.0 * t).min(1.0);
                (value * 14_000.0).trunc() as f32 / 32_768.0
            })
            .collect();
        assert_eq!(analyze(rate, &audio), Rhythm::default(), "{rate}, {hz}");
    }
}

#[test]
fn irregular_impulses_and_steady_noise_have_no_representative_bpm() {
    let mut seed = 17_u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed
    };
    let noise: Vec<_> = (0..80_000)
        .map(|_| (next() as i32) as f32 / i32::MAX as f32)
        .collect();
    let mut frames = vec![0];
    for _ in 0..60 {
        frames.push(frames.last().unwrap() + 640 + u64::from(next() % 6_560));
    }
    assert_eq!(analyze(8_000, &noise), Rhythm::default());
    assert_eq!(analyze(8_000, &impulses(&frames)), Rhythm::default());
}

#[test]
fn phase_can_shift_after_a_rest_without_inserting_clicks() {
    let mut frames: Vec<_> = (0..24).map(|i| 500 + i * 4_000).collect();
    let restart = frames.last().unwrap() + 34_000;
    frames.extend((0..8).map(|i| restart + i * 4_000));
    let rhythm = analyze(8_000, &impulses(&frames));
    assert_eq!(rhythm.bpm, Some(120.0));
    assert_eq!(rhythm.beat_frames, frames);
}
