//! A second major/minor comparison at the chosen loop tonic.
use super::{Evidence, MIN_PEAK_SHARE, tuning};

// One application to each mode. The original competition between
// tonics and the later comparison must use the same amount.
pub(super) fn penalty(chroma: &[f64; 12], root: usize) -> f64 {
    let thirds = chroma[(root + 3) % 12] + chroma[(root + 4) % 12];
    let missing = (1.0 - thirds / tuning::THIRD_FLOOR).max(0.0);
    let seventh = (chroma[(root + 10) % 12] / tuning::SEVENTH_FLOOR).min(1.0);
    (tuning::SEVENTH_GAIN * chroma[root]).min(tuning::SEVENTH_LIMIT) * missing * seventh
}

// The largest share sustained across two consecutive windows, after
// overtone suppression. Track each pitch independently of the chord.
#[derive(Default)]
pub(super) struct Sustained {
    previous: [f64; 12],
    pair: [f64; 12],
    level: f64,
}

impl Sustained {
    pub(super) fn add(&mut self, folded: &[f64; 12], weight: f64) {
        self.level = self.level.max(weight);
        for (i, &power) in folded.iter().enumerate() {
            let current = weight * (power - MIN_PEAK_SHARE).max(0.0);
            self.pair[i] = self.pair[i].max(self.previous[i].min(current));
            self.previous[i] = current;
        }
    }

    pub(super) fn blend(&mut self, dense: &Self, weight: f64) {
        // As with triads, extra phases do not multiply a maximum.
        let mix = |a, b| (1.0 - weight) * a + weight * b;
        for (a, b) in self.pair.iter_mut().zip(dense.pair) {
            *a = mix(*a, b);
        }
        self.level = mix(self.level, dense.level);
    }

    pub(super) fn contrast(&self, root: usize) -> f64 {
        if self.level == 0.0 {
            return 0.0;
        }
        let major = self.pair[(root + 4) % 12];
        let minor = self.pair[(root + 3) % 12];
        (major - minor) / (major + minor + MIN_PEAK_SHARE * self.level)
    }
}

pub(super) fn major_margin(audio: Evidence<'_>, chroma: &[f64; 12], root: usize, gap: f64) -> f64 {
    let c = |i: usize| chroma[(root + i) % 12];
    // Require a sparse major third with little competing minor third
    // and support for the tonic, fifth and a flat sixth or seventh.
    if c(4) <= 3.0 * c(3)
        || c(3) >= tuning::MIXED_FLOOR
        || c(3) + c(4) >= tuning::THIRD_FLOOR
        || c(0).min(c(7)) <= MIN_PEAK_SHARE
        || c(8) + c(10) < tuning::SEVENTH_FLOOR
    {
        return -gap;
    }
    let contrast = audio.signal.sustained.contrast(root);
    if contrast <= 0.5 {
        return -gap;
    }
    // A flat seventh costs major twice the penalty. Attenuate that
    // difference continuously between contrast 1/2 and 3/4.
    let clear = (4.0 * contrast - 2.0).min(1.0);
    let reduction = clear * (1.0 - c(3) / tuning::MIXED_FLOOR);
    -gap + 2.0 * penalty(chroma, root) * reduction
}
