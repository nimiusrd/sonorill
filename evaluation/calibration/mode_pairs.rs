//! Compile with an explicit list of separate rlibs. Every version sees the
//! same immutable PCM allocation. Gather in input order even with many jobs.
use baseline::{Key, Mode, PITCH_CLASSES, Tonality};
mod corpus;
use corpus::mode_corpus::{Exercise, cases};
use std::fmt::Write;

fn compare(x: Exercise) -> String {
    let (rate, pcm) = x.render();
    let a = Tonality::from_loop(rate, 1, &pcm).unwrap();
    let tonic = PITCH_CLASSES[x.case.tonic];
    let target = x
        .case
        .mode
        .map_or_else(|| tonic.to_string(), |mode| Key { tonic, mode }.to_string());
    let key = a.key.map(|k| k.to_string()).unwrap_or_default();
    let mut line = format!("{}\t{target}\t{key}\t{}", x.id(), a.confidence.to_bits());
    macro_rules! compare_with {
        ($version:ident) => {{
            let b = $version::Tonality::from_loop(rate, 1, &pcm).unwrap();
            assert_eq!(
                a.chroma.map(f64::to_bits),
                b.chroma.map(f64::to_bits),
                "{}",
                x.id()
            );
            let key = b.key.map(|k| k.to_string()).unwrap_or_default();
            write!(line, "\t{key}\t{}", b.confidence.to_bits()).unwrap();
        }};
    }
    // COMPARE
    line
}

fn main() {
    let jobs: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    assert!((1..=32).contains(&jobs));
    let exercises = cases(cfg!(replication));
    assert_eq!(exercises.len(), 14496);
    std::thread::scope(|scope| {
        let handles: Vec<_> = exercises
            .chunks(exercises.len().div_ceil(jobs))
            .map(|chunk| {
                scope.spawn(move || chunk.iter().copied().map(compare).collect::<Vec<_>>())
            })
            .collect();
        for handle in handles {
            for row in handle.join().unwrap() {
                println!("{row}");
            }
        }
    });
}
