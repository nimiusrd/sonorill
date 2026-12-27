//! A repeatable local timing check. Run with `cargo run --release --example throughput`.
//! The input is synthetic. This measures neither accuracy nor playback latency.

use sonorill::{Analyzer, SimilarityWeights, TrackFeatures, find_similar};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::{Duration, Instant};

// One second of filtered noise with two bursts. Generate outside the timed region.
fn signal(rate: u32, seed: u32) -> Vec<f32> {
    let mut state = seed;
    let mut filtered = 0.0;
    let alpha = 0.05 * (seed % 16 + 1) as f32;
    let mut samples = Vec::with_capacity(2 * rate as usize);
    for i in 0..rate {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (state as i32) as f32 / 2_147_483_648.0;
        filtered += alpha * (noise - filtered);
        let gain = if i % (rate / 2) < rate / 20 { 0.8 } else { 0.1 };
        samples.extend([gain * filtered, gain * noise]);
    }
    samples
}

fn analyze(rate: u32, samples: &[f32], seconds: usize) -> TrackFeatures {
    let mut analyzer = Analyzer::new(rate, 2).unwrap();
    for _ in 0..seconds {
        for block in samples.chunks(2 * 1024) {
            analyzer.process(block).unwrap();
        }
    }
    let report = analyzer.finish().unwrap();
    assert_eq!(report.frames, u64::from(rate) * seconds as u64);
    report.features().unwrap()
}

fn median<const N: usize>(mut run: impl FnMut()) -> Duration {
    run(); // Warm up once.
    let mut times: [Duration; N] = std::array::from_fn(|_| {
        let start = Instant::now();
        run();
        start.elapsed()
    });
    times.sort_unstable();
    times[N / 2]
}

fn main() {
    const SECONDS: usize = 180;
    println!("Stereo PCM, {SECONDS} s, median of 5 runs");
    for rate in [44_100, 48_000, 96_000] {
        let samples = signal(rate, 7);
        let elapsed = median::<5>(|| {
            black_box(analyze(rate, &samples, SECONDS));
        });
        let seconds = elapsed.as_secs_f64();
        println!(
            "{rate} Hz: {seconds:.3} s, {:.1}x real time",
            SECONDS as f64 / seconds
        );
    }

    // Exercise full-length comparisons. Reuse 16 summaries to keep setup short.
    let features: Vec<_> = (1..=16)
        .map(|seed| analyze(8000, &signal(8000, seed), 64))
        .collect();
    println!("TrackFeatures: {} bytes", size_of::<TrackFeatures>());
    println!("Discovery, top 5, median of 11 runs");
    for size in [1000, 10_000] {
        let catalog: BTreeMap<_, _> = (0..size)
            .map(|id| (id, features[id % features.len()]))
            .collect();
        let elapsed = median::<11>(|| {
            let hits = find_similar(&catalog, &0, 5, SimilarityWeights::DISCOVERY);
            assert_eq!(hits.len(), 5);
            black_box(hits);
        });
        println!("{size} entries: {:.3} ms", elapsed.as_secs_f64() * 1000.0);
    }
}
