//! Run inside a temporary copy of tonality.rs. No labelled inputs.
use super::*;

#[test]
fn a_challenge_needs_a_clear_sparse_third_in_the_rivals_direction() {
    for root in 0..12 {
        for (third, mode, opposite) in
            [(4, Mode::Major, Mode::Minor), (3, Mode::Minor, Mode::Major)]
        {
            let vote = |peak, pooled, other, rival| {
                let mut folded = [0.; 12];
                folded[root] = 0.45;
                folded[(root + 7) % 12] = 0.3;
                folded[(root + third) % 12] = peak;
                let mut signal = ChromaAccumulator::default();
                signal.triads.add(&folded, 1.);
                let mut chroma = [0.; 12];
                chroma[(root + third) % 12] = pooled;
                chroma[(root + 7 - third) % 12] = other;
                chroma[(root + 7) % 12] = 0.3;
                chroma[root] = 0.7 - pooled - other;
                Evidence {
                    signal: &signal,
                    seconds: 4.,
                    profile: KeyProfile::Loop,
                }
                .triad_support(&chroma, root, rival)
            };
            let clear = vote(0.1, 0.04, 0., mode);
            assert!(0.0 < clear && clear < tuning::MODE_LIMIT);
            // With only one maximum, twice the floor gives contrast 1/2.
            assert_eq!(vote(2.0 * MIN_PEAK_SHARE, 0.04, 0., mode), 0.);
            assert_eq!(vote(0.1, 0.04, 0., opposite), 0.);
            assert_eq!(vote(0.1, 0.004, 0.005, mode), 0.);
            assert_eq!(vote(0.1, tuning::THIRD_FLOOR, 0., mode), 0.);
            assert_eq!(vote(0.1, 0.04, tuning::MIXED_FLOOR, mode), 0.);
            assert_eq!(
                vote(0.1, 0.04, tuning::MIXED_FLOOR * 0.5, mode),
                clear * 0.5
            );
        }
    }
}
