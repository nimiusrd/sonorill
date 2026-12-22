use sonorill::{Analyzer, Error, FFT_SIZE, Report};
use std::f64::consts::TAU;

fn analyze(rate: u32, channels: u16, samples: &[f32]) -> Report {
    let mut analyzer = Analyzer::new(rate, channels).unwrap();
    analyzer.process(samples).unwrap();
    analyzer.finish().unwrap()
}

fn tone(i: usize, frequency: f64) -> f32 {
    (TAU * frequency * i as f64 / 48_000.0).sin() as f32
}

#[test]
fn chunk_boundaries_have_no_effect_even_inside_frames() {
    let samples: Vec<_> = (0..(FFT_SIZE * 3 + 17))
        .flat_map(|i| {
            if (3000..9000).contains(&i) {
                [0.0; 3]
            } else {
                [tone(i, 440.0), -0.3, tone(i, 1_000.0)]
            }
        })
        .collect();
    let reference = analyze(48_000, 3, &samples);
    for n in [1, 2, 3, 4, 17, 4095, 4096, 6144, 8195] {
        let mut analyzer = Analyzer::new(48_000, 3).unwrap();
        for block in samples.chunks(n) {
            analyzer.process(block).unwrap();
            analyzer.process(&[]).unwrap();
        }
        assert_eq!(reference, analyzer.finish().unwrap(), "chunk size {n}");
    }
}

#[test]
fn all_channels_contribute_even_when_opposite_in_polarity() {
    let samples: Vec<_> = (0..48_000)
        .flat_map(|i| {
            let x = 0.5 * tone(i, 750.0);
            [x, -x]
        })
        .collect();
    let r = analyze(48_000, 2, &samples);
    assert_eq!(r.frames, 48_000);
    assert_eq!(r.duration_seconds(), 1.0);
    assert_eq!(r.peak, 0.5);
    assert!((r.rms - 0.5 / 2.0_f64.sqrt()).abs() < 1e-7);
    assert!((r.peak_dbfs().unwrap() + 6.0206).abs() < 1e-4);
    assert!((r.rms_dbfs().unwrap() + 9.0309).abs() < 1e-4);
    assert_eq!(r.spectrum.dominant_hz, Some(750.0));
    assert!((r.spectrum.centroid_hz.unwrap() - 750.0).abs() < 1.0);
    assert!(r.spectrum.band_power[3] > 0.99);
    assert!((r.spectrum.band_power.iter().sum::<f64>() - 1.0).abs() < 1e-10);
}

#[test]
fn frequency_bands_track_power_across_channels() {
    let samples: Vec<_> = (0..48_000)
        .flat_map(|i| [tone(i, 750.0), 0.5 * tone(i, 3_000.0)])
        .collect();
    let bands = analyze(48_000, 2, &samples).spectrum.band_power;
    assert!((bands[3] - 0.8).abs() < 0.002);
    assert!((bands[4] - 0.2).abs() < 0.002);
}

#[test]
fn zero_power_has_no_decibels_or_dominant_frequency() {
    let r = analyze(8_000, 1, &[0.0; 8_000]);
    assert_eq!(r.silence.len(), 1);
    assert_eq!(r.silence[0], 0..8_000);
    assert_eq!(r.peak_dbfs(), None);
    assert_eq!(r.rms_dbfs(), None);
    assert_eq!(r.spectrum.dominant_hz, None);
    assert_eq!(r.spectrum.centroid_hz, None);
    assert_eq!(r.spectrum.band_power, [0.0; 7]);
}

#[test]
fn silence_requires_all_channels_and_rounds_duration_up() {
    let mut samples = vec![0.001; 2 * 34];
    for i in [11, 22] {
        samples[2 * i + 1] = -0.01;
    }
    let r = analyze(101, 2, &samples);
    // 11 frames reach 100 ms, the middle run of 10 does not.
    assert_eq!(r.silence, [0..11, 23..34]);
}

#[test]
fn waveform_bins_match_the_original_samples_including_the_final_bin() {
    for length in [1, 511, 512, 513, 1024, 1025, 8_195] {
        let samples: Vec<_> = (0..length)
            .flat_map(|i| [tone(i, 1200.0), tone(i, 350.0)])
            .collect();
        let w = analyze(48_000, 2, &samples).waveform;
        let width = w.frames_per_bin as usize * 2;
        assert!(w.bins.len() <= 512);
        assert_eq!(w.bins.len(), samples.len().div_ceil(width));
        for (bin, slice) in w.bins.iter().zip(samples.chunks(width)) {
            assert_eq!(bin.min, slice.iter().copied().reduce(f32::min).unwrap());
            assert_eq!(bin.max, slice.iter().copied().reduce(f32::max).unwrap());
        }
    }
}

#[test]
fn impulses_at_window_edges_keep_their_power_distribution() {
    for length in [1, FFT_SIZE / 2, FFT_SIZE, FFT_SIZE + 1, 2 * FFT_SIZE - 1] {
        let mut samples = vec![0.0; length];
        samples[length - 1] = 1.0;
        let r = analyze(8_000, 1, &samples);
        assert!((r.spectrum.centroid_hz.unwrap() - 2_000.0).abs() < 1e-8);
        assert_eq!(r.spectrum.band_power[6], 0.0);
    }
}

#[test]
fn invalid_formats_and_incomplete_streams_return_errors() {
    for (rate, channels) in [(0, 1), (48_000, 0), (48_000, 33)] {
        assert!(matches!(
            Analyzer::new(rate, channels),
            Err(Error::InvalidFormat)
        ));
    }
    let empty = Analyzer::new(44_100, 2).unwrap();
    assert!(matches!(empty.finish(), Err(Error::EmptyInput)));
    let mut partial = Analyzer::new(44_100, 2).unwrap();
    partial.process(&[0.0]).unwrap();
    assert!(matches!(partial.finish(), Err(Error::PartialFrame)));
}

#[test]
fn nonfinite_input_rejects_the_entire_chunk_and_allows_retry() {
    let mut analyzer = Analyzer::new(48_000, 2).unwrap();
    analyzer.process(&[0.1]).unwrap();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(matches!(
            analyzer.process(&[1.0, bad]),
            Err(Error::NonFiniteSample)
        ));
    }
    analyzer.process(&[1.25]).unwrap();
    assert_eq!(analyzer.finish().unwrap(), analyze(48_000, 2, &[0.1, 1.25]));
}
