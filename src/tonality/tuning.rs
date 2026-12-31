// Complete cycles only. See evaluation/loop-calibration.md.
pub(super) const LOOP_MAJOR: [f64; 12] =
    [5.0, 0.0, 2.0, 0.0, 3.0, 2.0, 0.0, 4.0, 0.0, 1.5, 1.25, 2.0];
pub(super) const LOOP_MINOR: [f64; 12] =
    [5.0, 0.0, 1.5, 3.5, 0.0, 2.0, 0.0, 3.0, 1.5, 0.0, 2.5, 0.5];

pub(super) const BASS_FLOOR: f64 = 0.025;
pub(super) const DENSE_FLOOR: f64 = 0.5;
pub(super) const FADE_SECONDS: f64 = 2.0;
pub(super) const MINIMUM_RELIEF: f64 = 0.25;
pub(super) const ROOT_INCREMENT: f64 = 0.1;

pub(super) const ROOT_WEIGHT: f64 = 2.0;
pub(super) const TONIC_GAIN: f64 = 0.25;
pub(super) const TONIC_LIMIT: f64 = 0.0625;

pub(super) const SCALE_SLOPE: f64 = 10.0;
pub(super) const DEGREE_FLOOR: f64 = 0.05;
pub(super) const CHORD_WEIGHT: f64 = 1.0;
pub(super) const RELATIVE_GAIN: f64 = 0.25;
pub(super) const RELATIVE_LIMIT: f64 = 0.1;

pub(super) const THIRD_FLOOR: f64 = 0.04;
pub(super) const SEVENTH_FLOOR: f64 = 0.04;
pub(super) const SEVENTH_GAIN: f64 = 0.25;
pub(super) const SEVENTH_LIMIT: f64 = 0.1;

pub(super) const MIXED_FLOOR: f64 = 0.04;
pub(super) const COLOR_FLOOR: f64 = 0.04;
pub(super) const MODE_START: f64 = 0.375;
pub(super) const MODE_END: f64 = 0.5;
pub(super) const SIXTH_WEIGHT: f64 = 1.0;
pub(super) const MODE_GAIN: f64 = 2.0;
pub(super) const LEADING_WEIGHT: f64 = 1.0;
pub(super) const CONFLICT_GAIN: f64 = 0.25;
pub(super) const CONFLICT_POWER: i32 = 2;
pub(super) const MODE_LIMIT: f64 = 0.25;

pub(super) const PAIR_SHRINK: f64 = 0.2;
pub(super) const PAIR_START: f64 = 0.25;
pub(super) const PAIR_END: f64 = 0.5;
pub(super) const DOMINANT_WEIGHT: f64 = 0.5;
pub(super) const PAIR_GAIN: f64 = 0.5;
pub(super) const PAIR_LIMIT: f64 = 0.0625;
