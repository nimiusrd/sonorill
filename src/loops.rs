use crate::{Error, SpectralAnalyzer, Tonality, validate_format};
use std::cmp::Ordering;

// Choose the lexicographically greatest circular sequence of complete
// frames, ordered first by power. Comparing the following frames breaks
// ties between repeated peaks, even if the seam falls inside a plateau.
fn origin(samples: &[f32], channels: usize) -> usize {
    let n = samples.len() / channels;
    let frame = |i: usize| {
        let start = (i % n) * channels;
        &samples[start..start + channels]
    };
    let power = |x: &[f32]| x.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>();
    let (mut a, mut b, mut equal) = (0, 1, 0);
    while a < n && b < n && equal < n {
        let left = frame(a + equal);
        let right = frame(b + equal);
        let cmp = power(left).total_cmp(&power(right)).then_with(|| {
            left.iter()
                .zip(right)
                .map(|(x, y)| x.total_cmp(y))
                .find(|&order| order != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        });
        // After k equal frames, every start in the losing prefix also
        // loses to its counterpart. This keeps the scan linear even
        // on constant and periodic input.
        match cmp {
            Ordering::Equal => {
                equal += 1;
                continue;
            }
            Ordering::Less => {
                a += equal + 1;
                if a == b {
                    a += 1;
                }
            }
            Ordering::Greater => {
                b += equal + 1;
                if a == b {
                    b += 1;
                }
            }
        }
        equal = 0;
    }
    a.min(b)
}

impl Tonality {
    /// Analyze one full cycle of interleaved PCM. Rotating the same cycle by
    /// any whole number of frames gives the same chroma, key and confidence.
    /// This picks a consistent starting point from the audio. It cannot
    /// tell whether two differently trimmed excerpts are the same loop.
    /// Loop-specific pitch profiles emphasize recurring notes without
    /// interpreting the chosen frame as a musical ending.
    ///
    /// Use [crate::Analyzer] when the input has a meaningful start and ending.
    /// The same sample rate, channel and PCM validation rules apply.
    /// See [crate::loop_wav_key] for WAV input.
    ///
    /// # Errors
    ///
    /// Returns [Error::InvalidFormat] for an invalid rate or channel count,
    /// [Error::EmptyInput] for an empty slice, [Error::PartialFrame] for an
    /// incomplete last frame or [Error::NonFiniteSample] for NaN or infinity.
    ///
    /// # Example
    ///
    /// ```
    /// let mut pcm = [0.0, 0.25, -0.5, 0.0, 0.25, -0.25];
    /// let first = sonorill::Tonality::from_loop(44_100, 2, &pcm)?;
    /// pcm.rotate_left(2);
    /// assert_eq!(first, sonorill::Tonality::from_loop(44_100, 2, &pcm)?);
    /// # Ok::<(), sonorill::Error>(())
    /// ```
    pub fn from_loop(sample_rate: u32, channels: u16, samples: &[f32]) -> Result<Self, Error> {
        validate_format(sample_rate, channels)?;
        let width = usize::from(channels);
        if samples.is_empty() {
            return Err(Error::EmptyInput);
        }
        if !samples.len().is_multiple_of(width) {
            return Err(Error::PartialFrame);
        }
        if !samples.iter().all(|x| x.is_finite()) {
            return Err(Error::NonFiniteSample);
        }

        let frames = (samples.len() / width) as u64;
        let mut spectrum = SpectralAnalyzer::for_loop(width, sample_rate, frames);
        let start = origin(samples, width) * width;
        for slice in [&samples[start..], &samples[..start]] {
            for frame in slice.chunks_exact(width) {
                spectrum.push(frame);
            }
        }
        Ok(spectrum.finish_loop(frames))
    }
}

#[cfg(test)]
mod tests {
    use super::origin;

    #[test]
    fn tied_peaks_match_the_greatest_rotation_even_on_periodic_input() {
        // Exhaust all small loops including constant signals, runs of tied
        // peaks that cross the seam, and shorter repeated periods.
        for n in 1..=8 {
            for mut bits in 0..3_u32.pow(n) {
                let pcm: Vec<u8> = (0..n)
                    .map(|_| {
                        let value = (bits % 3) as u8;
                        bits /= 3;
                        value
                    })
                    .collect();
                let data: Vec<_> = pcm.iter().copied().map(f32::from).collect();
                let start = origin(&data, 1);
                let rotation = |i| pcm[i..].iter().chain(&pcm[..i]);
                for other in 0..pcm.len() {
                    assert!(rotation(start).ge(rotation(other)), "{pcm:?} at {start}");
                }
            }
        }
    }

    #[test]
    fn compare_all_channels_before_breaking_an_energy_tie() {
        assert_eq!(origin(&[0.9, 0.0, 0.7, -0.7], 2), 1);
        assert_eq!(origin(&[0.0, 1.0, 1.0, 0.0, -1.0, 0.0], 2), 1);
        assert_eq!(origin(&[1.0, 0.0, 1.0, 0.0, 1.0, 0.25], 1), 4);
    }
}
