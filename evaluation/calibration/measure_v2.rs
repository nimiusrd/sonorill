//! Post-lock only. Both unmodified library APIs receive the same PCM slice.
use baseline::{Key, Mode, PITCH_CLASSES};
mod corpus;
use corpus::{Case, holdout_v2};

fn pair(set: &str, family: &str, case: Case, (rate, pcm): (u32, Vec<f32>)) {
    assert_eq!(pcm.len() < 8 * rate as usize, case.short);
    let a = baseline::Tonality::from_loop(rate, 1, &pcm).unwrap();
    let b = candidate::Tonality::from_loop(rate, 1, &pcm).unwrap();
    let tonic = PITCH_CLASSES[case.tonic];
    let label = case
        .mode
        .map_or_else(|| tonic.to_string(), |mode| Key { tonic, mode }.to_string());
    let left = a.key.map(|k| k.to_string()).unwrap_or_default();
    let right = b.key.map(|k| k.to_string()).unwrap_or_default();
    let same = a.chroma.map(f64::to_bits) == b.chroma.map(f64::to_bits);
    println!(
        "{set}\t{family}\t{}\t{label}\t{left}\t{right}\t{same}",
        case.short
    );
}

fn main() {
    corpus::audit();
    holdout_v2::audit();
    for case in holdout_v2::cases() {
        pair(
            "v2",
            &holdout_v2::family(case.family),
            case,
            holdout_v2::render(case),
        );
    }
    for case in corpus::cases(true) {
        pair("v1", &format!("{:02}", case.family), case, case.render());
    }
}
