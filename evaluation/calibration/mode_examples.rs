//! Two one-third exercises from training. In v2 the final vote changed
//! one major and three minor transpositions to their parallel keys.
use engine::{Key, Mode, PITCH_CLASSES, Tonality};
mod corpus;

fn main() {
    let mut n = 0;
    for x in corpus::mode_corpus::cases(false) {
        if !x.case.short
            || !matches!(
                (x.case.family, x.variant, x.case.mode),
                (8, 10, Some(Mode::Major)) | (4, 40, Some(Mode::Minor))
            )
        {
            continue;
        }
        let expected = Key {
            tonic: PITCH_CLASSES[x.case.tonic],
            mode: x.case.mode.unwrap(),
        };
        let (rate, pcm) = x.render();
        for gain in [1.0, 0.125] {
            let mut cut: Vec<_> = pcm.iter().map(|s| s * gain).collect();
            let result = Tonality::from_loop(rate, 1, &cut).unwrap();
            assert_eq!(result.key, Some(expected), "{}", x.id());
            cut.rotate_left(3011);
            assert_eq!(Tonality::from_loop(rate, 1, &cut).unwrap(), result);
        }
        n += 1;
    }
    assert_eq!(n, 24);
}
