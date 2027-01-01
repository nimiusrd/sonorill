//! Evidence that a third actually sounded with a given root and fifth.
//! Only used for complete cycles. See evaluation/mode-plan.md.
use super::MIN_PEAK_SHARE;

#[derive(Clone, Default)]
pub(super) struct Triads {
    major: [f64; 12],
    minor: [f64; 12],
    loudest: f64,
}

impl Triads {
    pub(super) fn add(&mut self, folded: &[f64; 12], weight: f64) {
        self.loudest = self.loudest.max(weight);
        for root in 0..12 {
            // Use the weakest member after overtone suppression. The
            // strongest such window can survive a much longer color tone.
            let pair = folded[root].min(folded[(root + 7) % 12]);
            if pair > MIN_PEAK_SHARE {
                let peak = |third: usize| {
                    let share = pair.min(folded[(root + third) % 12]);
                    weight * (share - MIN_PEAK_SHARE).max(0.0)
                };
                self.major[root] = self.major[root].max(peak(4));
                self.minor[root] = self.minor[root].max(peak(3));
            }
        }
    }

    pub(super) fn blend(&mut self, dense: &Self, weight: f64) {
        // Maxima do not grow in proportion to the number of phases.
        let mix = |a, b| (1.0 - weight) * a + weight * b;
        for i in 0..12 {
            self.major[i] = mix(self.major[i], dense.major[i]);
            self.minor[i] = mix(self.minor[i], dense.minor[i]);
        }
        self.loudest = mix(self.loudest, dense.loudest);
    }

    // Signed, gain-invariant contrast. Shrink quiet or contested evidence
    // towards zero. Silence and an absent triad must leave the vote intact.
    pub(super) fn strength(&self, root: usize) -> f64 {
        let (major, minor) = (self.major[root], self.minor[root]);
        if self.loudest == 0.0 {
            return 0.0;
        }
        (major - minor) / (major + minor + MIN_PEAK_SHARE * self.loudest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(root: usize, third: usize, level: f64) -> [f64; 12] {
        let mut folded = [0.0; 12];
        folded[root] = 0.4;
        folded[(root + 7) % 12] = 0.3;
        folded[(root + third) % 12] = level;
        folded
    }

    #[test]
    fn concurrent_thirds_are_signed_bounded_and_gain_invariant() {
        for root in 0..12 {
            for (third, sign) in [(4, 1.0), (3, -1.0)] {
                let mut votes = Triads::default();
                assert_eq!(votes.strength(root), 0.0);
                let frame = chord(root, third, 0.25);
                votes.add(&frame, 2.0);
                let contrast = votes.strength(root);
                assert!(0.0 < sign * contrast && sign * contrast < 1.0);
                let mut quieter = Triads::default();
                quieter.add(&frame, 0.25);
                assert_eq!(quieter.strength(root), contrast);
                // Repeated neutral windows cannot dilute the best event.
                for _ in 0..20 {
                    votes.add(&chord(root, third, 0.0), 2.0);
                }
                assert_eq!(votes.strength(root), contrast);
                votes.add(&chord(root, 7 - third, 0.25), 2.0);
                assert_eq!(votes.strength(root), 0.0);
            }
        }
    }

    #[test]
    fn the_same_pooled_notes_in_different_windows_do_not_count() {
        let full = chord(0, 4, 0.2);
        for i in [0, 4, 7] {
            let mut split = Triads::default();
            let mut pair = full;
            let mut note = [0.0; 12];
            note[i] = pair[i];
            pair[i] = 0.0;
            split.add(&pair, 1.0);
            split.add(&note, 1.0);
            assert_eq!(split.strength(0), 0.0);
            split.add(&chord(0, 4, MIN_PEAK_SHARE), 1.0);
            assert_eq!(split.strength(0), 0.0);
        }
    }

    #[test]
    fn dense_maxima_crossfade_without_counting_phases() {
        let mut sparse = Triads::default();
        let mut dense = Triads::default();
        sparse.add(&chord(0, 4, 0.2), 1.0);
        for _ in 0..super::super::PHASES {
            dense.add(&chord(0, 3, 0.2), 1.0);
        }
        let full = sparse.strength(0);
        sparse.blend(&dense, 0.0);
        assert_eq!(sparse.strength(0), full);
        sparse.blend(&dense, 0.5);
        assert_eq!(sparse.strength(0), 0.0);
        sparse.blend(&dense, 1.0);
        assert_eq!(sparse.strength(0), -full);
    }
}
