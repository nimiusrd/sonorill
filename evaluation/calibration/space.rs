//! Independent discrete prior on correlation shapes and bounded votes.
use crate::corpus::Random;
use std::fmt::Write;

pub const TRIALS: u64 = 1 << 20;
pub const SEED: u64 = 0x534F_4E4F_5249_4C4C;

// The search never loads the release weights. Emit the chosen constants as
// Rust source so that replay can compare them byte for byte with the build.
macro_rules! parameters {
    ($($($field:ident: $ty:ty),+;)+) => {
        #[derive(Clone, Copy, Default)]
        pub struct Params { $($(pub $field: $ty,)+)+ }

        impl Params {
            pub fn source(self) -> String {
                let mut result = String::from("// Complete cycles only. See evaluation/loop-calibration.md.\n");
                $(
                    $(
                        writeln!(result, "pub(super) const {}: {} = {:?};",
                            stringify!($field).to_ascii_uppercase(), stringify!($ty), self.$field).unwrap();
                    )+
                    result.push('\n');
                )+
                result
            }
        }
    };
}

parameters! {
    loop_major: [f64; 12], loop_minor: [f64; 12];
    bass_floor: f64, dense_floor: f64, fade_seconds: f64, minimum_relief: f64, root_increment: f64;
    root_weight: f64, tonic_gain: f64, tonic_limit: f64;
    scale_slope: f64, degree_floor: f64, chord_weight: f64, relative_gain: f64, relative_limit: f64;
    third_floor: f64, seventh_floor: f64, seventh_gain: f64, seventh_limit: f64;
    mixed_floor: f64, color_floor: f64, mode_start: f64, mode_end: f64, sixth_weight: f64,
    mode_gain: f64, leading_weight: f64, conflict_gain: f64, conflict_power: i32, mode_limit: f64;
    pair_shrink: f64, pair_start: f64, pair_end: f64, dominant_weight: f64, pair_gain: f64, pair_limit: f64;
}

// These three parameters affect accumulation. Cache all combinations,
// independently of the later votes, for each synthetic waveform.
const BASS: [f64; 5] = [1. / 128., 1. / 64., 1. / 32., 1. / 16., 1. / 8.];
const DENSE: [f64; 3] = [0.25, 0.5, 0.75];
const FADE: usize = 4;
pub const FRONTS: usize = BASS.len() * DENSE.len() * FADE;
pub const WIDTHS: usize = FADE;

impl Params {
    pub fn front(self) -> usize {
        let b = BASS.iter().position(|&x| x == self.bass_floor).unwrap();
        let d = DENSE.iter().position(|&x| x == self.dense_floor).unwrap();
        (b * DENSE.len() + d) * FADE + self.fade_seconds as usize - 1
    }

    pub fn with_front(mut self, n: usize) -> Self {
        self.bass_floor = BASS[n / (FADE * DENSE.len())];
        self.dense_floor = DENSE[n / FADE % DENSE.len()];
        self.fade_seconds = (1 + n % FADE) as f64;
        self
    }
}

impl Random {
    fn pick(&mut self, choices: &[f64]) -> f64 {
        choices[(self.next() % choices.len() as u64) as usize]
    }

    fn steps(&mut self, low: u64, high: u64) -> f64 {
        (low + self.next() % (high + 1 - low)) as f64
    }

    fn profile(&mut self, minor: bool) -> [f64; 12] {
        // Pearson correlation eliminates absolute scale. Use the tonic
        // as the unit. Prioritize chord tones. The native seventh bounds its alternative.
        let mut p = [0.0; 12];
        p[0] = 1.0;
        let third = if minor { 3 } else { 4 };
        p[third] = self.steps(8, 15) / 16.;
        p[7] = self.steps(8, 16) / 16.;
        for pitch in [2, 5, if minor { 8 } else { 9 }, if minor { 10 } else { 11 }] {
            p[pitch] = self.steps(2, 8) / 16.;
        }
        let seventh = if minor { 10 } else { 11 };
        p[21 - seventh] = self.steps(1, (p[seventh] * 16.) as u64) / 16.;
        p
    }

    fn floor(&mut self) -> f64 {
        self.pick(&[1., 2., 3., 4., 6., 8., 12.]) / 96.
    }
    fn fraction(&mut self) -> f64 {
        self.pick(&[0.25, 0.5, 0.75, 1.0])
    }
    fn bound(&mut self) -> f64 {
        self.pick(&[1., 2., 3., 4., 6., 8.]) / 32.
    }
    fn ramp(&mut self) -> (f64, f64) {
        let start = self.steps(1, 4);
        let end = self.steps(start as u64 + 1, 7);
        (start / 8., end / 8.)
    }
}

pub fn draw(id: u64) -> Params {
    let mut r = Random(SEED ^ id);
    let front = (r.next() % FRONTS as u64) as usize;
    let tonic_limit = r.bound();
    let relative_limit = r.bound();
    let seventh_limit = r.bound();
    let pair_limit = r.bound();
    let (mode_start, mode_end) = r.ramp();
    let (pair_start, pair_end) = r.ramp();
    Params {
        loop_major: r.profile(false),
        loop_minor: r.profile(true),
        minimum_relief: r.steps(0, 4) / 8.,
        root_increment: r.steps(0, 6) / 10.,
        root_weight: r.pick(&[1., 1.5, 2., 3., 4.]),
        tonic_gain: tonic_limit * r.pick(&[4., 8., 16.]),
        tonic_limit,
        scale_slope: r.pick(&[4., 5., 6., 8., 12., 16., 24.]),
        degree_floor: r.steps(1, 8) / 56.,
        chord_weight: r.fraction(),
        relative_gain: relative_limit * r.pick(&[1., 2., 4., 8.]),
        relative_limit,
        third_floor: r.floor(),
        seventh_floor: r.floor(),
        seventh_gain: seventh_limit * r.pick(&[2., 4., 8.]),
        seventh_limit,
        mixed_floor: r.floor(),
        color_floor: r.floor(),
        mode_start,
        mode_end,
        sixth_weight: r.pick(&[0.25, 0.5, 1., 1.5, 2.]),
        mode_gain: r.pick(&[0.25, 0.5, 1., 2., 4.]),
        leading_weight: r.pick(&[0.25, 0.5, 1., 2., 4.]),
        conflict_gain: r.bound() * 2.,
        conflict_power: r.steps(1, 4) as i32,
        mode_limit: r.bound() * 2.,
        pair_shrink: r.pick(&[1., 2., 4., 8., 16.]) / 32.,
        pair_start,
        pair_end,
        dominant_weight: r.fraction(),
        pair_gain: pair_limit * r.pick(&[2., 4., 8., 16.]),
        pair_limit,
        ..Params::default()
    }
    .with_front(front)
}
