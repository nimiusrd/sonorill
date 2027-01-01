//! Append to a temporary copy of the chosen module. No labelled inputs.
use super::*;
use crate::tonality::{ChromaAccumulator, KeyProfile};

#[test]
fn a_sustained_major_third_can_only_refund_the_seventh_penalty() {
    for root in 0..12 {
        let at = |n: usize| (root + n) % 12;
        let mut chroma = [0.; 12];
        chroma[at(0)] = 0.4;
        chroma[at(4)] = 0.03125;
        chroma[at(7)] = 0.3;
        chroma[at(8)] = 0.08;
        chroma[at(10)] = tuning::SEVENTH_FLOOR / 2.0;
        chroma[at(2)] = 1. - chroma.iter().sum::<f64>();
        let paid = 0.125 * 0.75 * 0.5;
        assert_eq!(penalty(&chroma, root), paid);
        let gap = 0.28;
        let test = |window_third, pool: &[f64; 12]| {
            let mut signal = ChromaAccumulator::new(KeyProfile::Loop);
            let mut window = [0.; 12];
            window[root] = 0.35;
            window[at(7)] = 0.25;
            window[at(4)] = window_third;
            for _ in 0..2 {
                signal.triads.add(&window, 1.);
                signal.sustained.add(&window, 1.);
            }
            let audio = Evidence {
                signal: &signal,
                seconds: 4.,
                profile: KeyProfile::Loop,
            };
            major_margin(audio, pool, root, gap)
        };
        assert_eq!(test(0.02, &chroma), -gap);
        // With no rival and unit window weight, these powers produce
        // contrasts 5/8 and 3/4, hence a half and a full reduction.
        for (power, fraction) in [(0.01 / 0.375, 0.5), (0.04, 1.), (0.1, 1.)] {
            let expected = -gap + 2. * paid * fraction;
            assert!((test(power, &chroma) - expected).abs() < 1e-14);
        }
        for (step, value) in [
            (0, 0.),
            (3, tuning::MIXED_FLOOR),
            (4, tuning::THIRD_FLOOR),
            (7, 0.),
        ] {
            let mut invalid = chroma;
            invalid[at(step)] = value;
            assert_eq!(test(0.1, &invalid), -gap);
        }
        chroma[at(8)] = 0.;
        assert_eq!(test(0.1, &chroma), -gap);
    }
}

#[test]
fn isolated_or_discontinuous_thirds_do_not_count_as_sustained() {
    for root in 0..12 {
        let third = |n: usize| {
            let mut x = [0.; 12];
            x[(root + n) % 12] = 0.05;
            x
        };
        let mut regular = Sustained::default();
        assert_eq!(regular.contrast(root), 0.);
        regular.add(&third(4), 1.);
        regular.add(&[0.; 12], 0.);
        regular.add(&third(4), 1.);
        assert_eq!(regular.contrast(root), 0.);
        regular.add(&third(4), 1.);
        let peak = regular.contrast(root);
        assert!((peak - 0.8).abs() < 1e-14);
        let mut dense = Sustained::default();
        for _ in 0..8 {
            dense.add(&third(3), 1.);
        }
        assert_eq!(dense.contrast(root), -peak);
        regular.blend(&dense, 0.5);
        assert_eq!(regular.contrast(root), 0.);
    }
}
