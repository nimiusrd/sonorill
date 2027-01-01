//! The two independent archives receive identical slices for loops and
//! ordinary recordings. Probe the CLI with a differential training input.
use baseline::{Key, Mode, PITCH_CLASSES};
mod corpus;
use corpus::Case;
use std::io::Write;

fn recording(pcm: &[f32], rate: u32) {
    let mut a = baseline::Analyzer::new(rate, 1).unwrap();
    let mut b = candidate::Analyzer::new(rate, 1).unwrap();
    for chunk in pcm.chunks(1337) {
        a.process(chunk).unwrap();
        b.process(chunk).unwrap();
    }
    let left = a.finish().unwrap().tonality;
    let right = b.finish().unwrap().tonality;
    assert_eq!(
        left.key.map(|k| k.to_string()),
        right.key.map(|k| k.to_string())
    );
    assert_eq!(left.confidence.to_bits(), right.confidence.to_bits());
    assert_eq!(
        left.chroma.map(f64::to_bits),
        right.chroma.map(f64::to_bits)
    );
}

fn pair(set: &str, family: &str, case: Case, rate: u32, pcm: &[f32]) {
    assert_eq!(pcm.len() < 8 * rate as usize, case.short);
    let a = baseline::Tonality::from_loop(rate, 1, pcm).unwrap();
    let b = candidate::Tonality::from_loop(rate, 1, pcm).unwrap();
    assert_eq!(a.chroma.map(f64::to_bits), b.chroma.map(f64::to_bits));
    let tonic = PITCH_CLASSES[case.tonic];
    let target = case
        .mode
        .map_or_else(|| tonic.to_string(), |mode| Key { tonic, mode }.to_string());
    let old = a.key.map(|k| k.to_string()).unwrap_or_default();
    let new = b.key.map(|k| k.to_string()).unwrap_or_default();
    let length = if case.short { "short" } else { "long" };
    let mode = case.mode.map_or("Root".to_string(), |m| format!("{m:?}"));
    println!(
        "{set}\t{family}/{}/{mode}/{length}/{}\t{target}\t{old}\t{new}",
        case.tonic, case.layer
    );
}

// Encode once, then compare CLI output against each library on the actual
// quantized samples. A difference on this training example detects swapped
// binaries even if the two engines agree on every CC0 loop.
fn probe() {
    for x in corpus::mode_corpus::cases(false) {
        let (rate, samples) = x.render();
        let words: Vec<_> = samples
            .iter()
            .map(|s| (s * 32768.).round() as i16)
            .collect();
        let pcm: Vec<_> = words.iter().map(|&w| f32::from(w) / 32768.).collect();
        let a = baseline::Tonality::from_loop(rate, 1, &pcm).unwrap();
        let b = candidate::Tonality::from_loop(rate, 1, &pcm).unwrap();
        let old = a.key.map(|k| k.to_string()).unwrap_or_default();
        let new = b.key.map(|k| k.to_string()).unwrap_or_default();
        if old != new {
            println!("{rate}\t{}", x.id());
            println!("{old}\t{}\t{:?}", a.confidence, a.chroma);
            println!("{new}\t{}\t{:?}", b.confidence, b.chroma);
            let bytes: Vec<u8> = words.into_iter().flat_map(i16::to_le_bytes).collect();
            std::io::stdout().write_all(&bytes).unwrap();
            return;
        }
    }
    panic!("no differential probe");
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("probe") {
        return probe();
    }
    use corpus::holdout_v2 as v2;
    corpus::audit();
    v2::audit();
    for case in v2::cases() {
        let (rate, pcm) = v2::render(case);
        pair("v2", &v2::family(case.family), case, rate, &pcm);
    }
    let mut count = 0;
    for case in corpus::cases(true) {
        let (rate, pcm) = case.render();
        pair("v1", &format!("{:02}", case.family), case, rate, &pcm);
        recording(&pcm, rate);
        count += 1;
        // Repeat the 48 long family-19 examples with the same fade as v2.
        if case.family == 19 && !case.short {
            let mut long = pcm.repeat(4);
            let n = long.len();
            for (j, x) in long.iter_mut().enumerate() {
                *x *= (n - j) as f32 / n as f32;
            }
            recording(&long, rate);
            count += 1;
        }
    }
    println!("recordings\t{count}");
}
