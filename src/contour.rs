//! Compact changes in pitch-class balance over the length of a recording.

use crate::SECTIONS;

const CLASSES: usize = 12;
const BLOCKS: usize = SECTIONS * 16;
type Row = [f64; CLASSES];

/// Order-sensitive pitch movement in [SECTIONS] equal parts of a recording.
/// The average for each pitch class is removed so that the same sustained
/// chord throughout two tracks cannot count as a shared progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchContour {
    // Contiguous time series make comparing pitch shifts inexpensive.
    values: [[i8; SECTIONS]; CLASSES],
    energy: i32,
    moving: bool,
}

impl PitchContour {
    fn from_sections(mut sections: [Row; SECTIONS]) -> Option<Self> {
        let mut mean = [0.0; CLASSES];
        let mut power = 0.0;
        let mut total = 0.0;
        let mut profile = [0.0; CLASSES];
        for row in &mut sections {
            let mass = row.iter().sum::<f64>();
            if mass > 0.0 {
                // Retain less influence from faint sections. Leave rests at
                // zero instead of turning them into a pitch distribution.
                let weight = mass.sqrt();
                total += mass;
                for (i, x) in row.iter_mut().enumerate() {
                    *x = (*x / mass - 1.0 / CLASSES as f64) * weight;
                    profile[i] += *x * weight;
                    mean[i] += *x / SECTIONS as f64;
                    power += *x * *x;
                }
            }
        }
        let mut maximum = 0.0_f64;
        let mut variation = 0.0;
        for row in &mut sections {
            for (x, center) in row.iter_mut().zip(mean) {
                *x -= center;
                maximum = maximum.max(x.abs());
                variation += *x * *x;
            }
        }
        // Avoid magnifying roundoff and faint fluctuations in steady notes.
        if variation <= power / 1024.0 {
            return None;
        }
        // Remove the projection onto the section weights. A single note
        // fading in and out has no residual, even with long rests. Only
        // try transpositions if pitch accounts for most of the movement.
        let fixed = profile.iter().map(|x| x * x).sum::<f64>() / total;
        let moving = power - fixed > 0.5 * variation;
        let values =
            std::array::from_fn(|i| sections.map(|row| (127.0 * row[i] / maximum).round() as i8));
        let energy = values.iter().flatten().map(|&x| i32::from(x).pow(2)).sum();
        Some(Self {
            values,
            energy,
            moving,
        })
    }

    /// Positive part of the cosine similarity in 0..=1, aligned by relative
    /// time and absolute pitch class. Opposing changes score zero.
    pub fn similarity(&self, other: &Self) -> f64 {
        (f64::from(self.dot(&other.values)) / self.norm_product(other)).clamp(0.0, 1.0)
    }

    pub(crate) fn transpositions(&self, other: &Self) -> impl Iterator<Item = (usize, f64)> {
        let mut dots = [0; CLASSES - 1];
        if self.moving && other.moving {
            // Each cyclic shift is a contiguous view of two copies.
            let repeated = [other.values; 2];
            for (i, dot) in dots.iter_mut().enumerate() {
                *dot = self.dot(&repeated.as_flattened()[1 + i..]);
            }
        }
        // Share the normalization and skip division for weak matches.
        let norm = self.norm_product(other);
        dots.into_iter().enumerate().filter_map(move |(i, dot)| {
            let dot = f64::from(dot);
            (dot > 0.5 * norm).then(|| (i + 1, (dot / norm).min(1.0)))
        })
    }

    fn norm_product(&self, other: &Self) -> f64 {
        (f64::from(self.energy) * f64::from(other.energy)).sqrt()
    }

    #[inline]
    fn dot(&self, rows: &[[i8; SECTIONS]]) -> i32 {
        // 16 * 12 * 127² fits in i32. The product of the norms needs f64.
        let mut dot = 0;
        for (a, b) in self.values.iter().zip(&rows[..CLASSES]) {
            for (&x, &y) in a.iter().zip(b) {
                dot += i32::from(x) * i32::from(y);
            }
        }
        dot
    }
}

// Accumulate the regular pitch windows only. Periodic pairwise coarsening
// bounds storage even for streams whose duration is unknown.
#[derive(Default)]
pub(crate) struct PitchHistory {
    blocks: Vec<Row>,
    windows: u64,
    shift: u32,
}

impl PitchHistory {
    pub(crate) fn push(&mut self, frame: Row) {
        if self.windows.is_multiple_of(1 << self.shift) {
            if self.blocks.len() == BLOCKS {
                for i in 0..BLOCKS / 2 {
                    let [a, b] = [self.blocks[2 * i], self.blocks[2 * i + 1]];
                    self.blocks[i] = std::array::from_fn(|k| a[k] + b[k]);
                }
                self.blocks.truncate(BLOCKS / 2);
                self.shift += 1;
            }
            self.blocks.push([0.0; CLASSES]);
        }
        let block = self.blocks.last_mut().expect("first window starts a block");
        for (sum, x) in block.iter_mut().zip(frame) {
            *sum += x;
        }
        self.windows += 1;
    }

    fn sections(&self) -> Option<[Row; SECTIONS]> {
        if self.windows < SECTIONS as u64 {
            return None;
        }
        let mut sections = [[0.0; CLASSES]; SECTIONS];
        // Split a block crossing a section boundary by its actual overlap,
        // including the partial block at the end. Count time in 1/16 hops.
        let width = 1_u64 << self.shift;
        for (i, row) in self.blocks.iter().enumerate() {
            let start = i as u64 * width;
            let end = (start + width).min(self.windows) * SECTIONS as u64;
            let start = start * SECTIONS as u64;
            let mut cursor = start;
            while cursor < end {
                let index = cursor / self.windows;
                let stop = end.min((index + 1) * self.windows);
                let fraction = (stop - cursor) as f64 / (end - start) as f64;
                for (sum, value) in sections[index as usize].iter_mut().zip(row) {
                    *sum += fraction * value;
                }
                cursor = stop;
            }
        }
        Some(sections)
    }

    pub(crate) fn finish(self) -> Option<PitchContour> {
        PitchContour::from_sections(self.sections()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarsening_preserves_all_windows_including_the_partial_block() {
        let mut history = PitchHistory::default();
        assert!(history.sections().is_none());
        let mut expected = [0.0; CLASSES];
        for n in 1..=17 * BLOCKS + 3 {
            let mut frame = [0.0; CLASSES];
            frame[n % CLASSES] = n as f64;
            expected[n % CLASSES] += n as f64;
            history.push(frame);
            assert!(history.blocks.len() <= BLOCKS);
            if [
                SECTIONS,
                BLOCKS,
                BLOCKS + 1,
                2 * BLOCKS - 1,
                17 * BLOCKS + 3,
            ]
            .contains(&n)
            {
                let rows = history.sections().unwrap();
                for (k, value) in expected.iter().enumerate() {
                    let total = rows.iter().map(|row| row[k]).sum::<f64>();
                    assert!((total - value).abs() < 1e-7);
                }
            }
        }
    }

    #[test]
    fn rests_keep_their_position_and_static_pitch_has_no_contour() {
        let mut frame = [0.0; CLASSES];
        frame[4] = 1.0;
        let mut history = PitchHistory::default();
        for _ in 0..(5 * BLOCKS + 1) {
            history.push(frame);
        }
        assert!(history.finish().is_none());
        let contour = |reverse| {
            let mut history = PitchHistory::default();
            for i in 0..2 * BLOCKS {
                history.push(if (i < BLOCKS) == reverse {
                    frame
                } else {
                    [0.0; CLASSES]
                });
            }
            history.finish().unwrap()
        };
        let a = contour(true);
        let b = contour(false);
        assert_eq!(a.similarity(&a), 1.0);
        assert_eq!(a.similarity(&b), 0.0);
    }

    #[test]
    fn shifted_dot_products_match_rotations_and_exclude_the_halfway_boundary() {
        let contour = |active: &[usize]| {
            let mut values = [[0; SECTIONS]; CLASSES];
            for &i in active {
                values[i][0] = 127;
                values[i][1] = -127;
            }
            PitchContour {
                values,
                energy: active.len() as i32 * 2 * 127 * 127,
                moving: true,
            }
        };
        // Exactly one of two notes aligns. A cosine of 0.5 is insufficient.
        let a = contour(&[0, 1]);
        let b = contour(&[1, 3]);
        assert_eq!(a.similarity(&b), 0.5);
        assert_eq!(a.transpositions(&b).count(), 0);

        let a = contour(&[0, 1, 2, 5, 6, 10]);
        for mut b in [a, contour(&[0, 1, 4, 5, 6]), contour(&[2, 5, 6, 9, 11])] {
            let actual: Vec<_> = a.transpositions(&b).collect();
            let mut expected = Vec::new();
            for shift in 1..CLASSES {
                b.values.rotate_left(1);
                let score = a.similarity(&b);
                if score > 0.5 {
                    expected.push((shift, score));
                }
            }
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn a_pitch_shift_must_explain_the_entire_progression_in_either_direction() {
        let make = |offset: usize, moving: bool| {
            let rows = std::array::from_fn(|i| {
                let mut row = [0.0; CLASSES];
                let note = if moving { i * 7 } else { 0 };
                row[(note + offset) % CLASSES] = (i % 5) as f64;
                row[(note + offset + 4) % CLASSES] = 0.5 * (i % 5) as f64;
                row
            });
            PitchContour::from_sections(rows).unwrap()
        };
        let a = make(0, true);
        for k in 1..CLASSES {
            let b = make(k, true);
            assert_eq!(a.transpositions(&b).collect::<Vec<_>>(), [(k, 1.0)]);
            assert_eq!(
                b.transpositions(&a).collect::<Vec<_>>(),
                [(CLASSES - k, 1.0)]
            );
        }
        let fixed = make(0, false);
        let shifted = make(2, false);
        let mut aligned = shifted;
        aligned.values.rotate_left(2);
        assert_eq!(fixed.similarity(&aligned), 1.0);
        assert_eq!(fixed.transpositions(&shifted).count(), 0);
        assert_eq!(fixed.transpositions(&a).count(), 0);
    }
}
