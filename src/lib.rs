//! Streaming audio analysis, track metrics and similarity search.
//!
//! Feed interleaved PCM to [Analyzer] or pass a WAV stream to [analyze_wav].
//! Use one analyzer per recording, with chunks in playback order. No audio
//! device, network connection or external decoder is needed for PCM input.
//!
//! ```
//! use sonorill::Analyzer;
//!
//! let mut analyzer = Analyzer::new(48_000, 2)?;
//! analyzer.process(&[0.25, -0.25, 0.5])?;
//! analyzer.process(&[-0.5])?;
//! let report = analyzer.finish()?;
//! assert_eq!(report.frames, 2);
//! assert_eq!(report.peak, 0.5);
//! # Ok::<(), sonorill::Error>(())
//! ```
//!
//! # Choosing an entry point
//!
//! - For a recording, [Analyzer::finish] returns a [Report]. Tempo and key
//!   can be absent even for valid audio. Confidence scores are heuristic.
//! - For a single repeating cycle, use [Tonality::from_loop] or [loop_wav_key].
//! - For two disjoint estimates, use [KeyCheck::ranges] or [check_wav_key].
//! - For a collection, keep [Report::features] in a [`BTreeMap`](std::collections::BTreeMap).
//!   Start with [find_similar]. Use [find_similar_by_work] to group recordings,
//!   [find_diverse] to reduce repetition or [find_neighbors] for shared neighbors.
//!
//! Analysis can allocate and perform FFTs during [Analyzer::process]. Use a
//! worker thread when the playback callback has a deadline. Memory for detected
//! events and level summaries grows with the recording.

#![deny(missing_docs)]

mod cepstrum;
mod contour;
mod error;
mod loops;
mod metrics;
mod rhythm;
mod similarity;
mod spectrum;
mod texture;
mod tonality;
mod wav;
mod waveform;

pub use cepstrum::{MFCC_COUNT, Mfcc, MfccCorrelations};
pub use contour::PitchContour;
pub use error::Error;
pub use metrics::{Metrics, SECTIONS};
pub use rhythm::Rhythm;
pub use similarity::{
    Match, Similarity, SimilarityWeights, TrackFeatures, find_diverse, find_diverse_by_work,
    find_neighbors, find_neighbors_by_work, find_similar, find_similar_by_work,
};
pub use spectrum::{BAND_EDGES_HZ, FFT_SIZE, Spectrum};
pub use texture::Texture;
pub use tonality::{Key, KeyCheck, Mode, PITCH_CLASSES, Tonality};
pub use wav::{analyze_wav, check_wav_key, loop_wav_key};
pub use waveform::{Envelope, Waveform};

use metrics::Levels;
use rhythm::RhythmAnalyzer;
use spectrum::SpectralAnalyzer;
use std::ops::Range;

const SILENCE_PEAK: f32 = 0.001;

/// One report per stream. Frame indices count all channels at one time instant.
#[derive(Debug, PartialEq)]
pub struct Report {
    /// Frames per second.
    pub sample_rate: u32,
    /// Number of interleaved channels.
    pub channels: u16,
    /// Total number of complete frames.
    pub frames: u64,
    /// Largest absolute sample across all channels, in linear units.
    pub peak: f32,
    /// Root mean square across all samples, in linear units.
    pub rms: f64,
    /// Half-open frame ranges at or below -60 dBFS on every channel for at least 100 ms.
    pub silence: Vec<Range<u64>>,
    /// Time-ordered min/max envelopes for display.
    pub waveform: Waveform,
    /// Power distribution averaged over time and channels.
    pub spectrum: Spectrum,
    /// Representative tempo and detected beat positions.
    pub rhythm: Rhythm,
    /// Octave-folded pitch content and estimated global key.
    pub tonality: Tonality,
    /// Spectral changes, timbre, pitch movement and short-term onset timing.
    pub texture: Texture,
    /// Relative musical attributes and level contour used for comparison.
    pub metrics: Metrics,
}

impl Report {
    /// Duration of this stream in seconds.
    pub fn duration_seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.sample_rate)
    }

    /// Sample peak in dBFS, or None for digital silence.
    pub fn peak_dbfs(&self) -> Option<f64> {
        dbfs(f64::from(self.peak))
    }

    /// RMS in dBFS, referenced to a unit-amplitude square wave.
    /// Returns None for digital silence.
    pub fn rms_dbfs(&self) -> Option<f64> {
        dbfs(self.rms)
    }
}

fn dbfs(amplitude: f64) -> Option<f64> {
    (amplitude > 0.0).then(|| 20.0 * amplitude.log10())
}

/// An incremental analyzer for a single PCM stream.
pub struct Analyzer {
    sample_rate: u32,
    channels: u16,
    frames: u64,
    partial: Vec<f32>,
    peak: f32,
    sum_squares: f64,
    quiet_since: Option<u64>,
    silence: Vec<Range<u64>>,
    waveform: Waveform,
    spectrum: SpectralAnalyzer,
    rhythm: RhythmAnalyzer,
    levels: Levels,
}

fn validate_format(sample_rate: u32, channels: u16) -> Result<(), Error> {
    if sample_rate == 0 || !(1..=32).contains(&channels) {
        return Err(Error::InvalidFormat);
    }
    Ok(())
}

impl Analyzer {
    /// Create an analyzer for a positive sample rate and 1 to 32 channels.
    ///
    /// # Errors
    ///
    /// Returns [Error::InvalidFormat] for a zero rate or unsupported channel count.
    pub fn new(sample_rate: u32, channels: u16) -> Result<Self, Error> {
        Self::with_frames(sample_rate, channels, None)
    }

    // A WAV declares its length up front. Avoid the extra pitch transforms
    // entirely when a short-excerpt estimate will never be used.
    fn with_frames(sample_rate: u32, channels: u16, frames: Option<u64>) -> Result<Self, Error> {
        validate_format(sample_rate, channels)?;
        Ok(Self {
            sample_rate,
            channels,
            frames: 0,
            partial: Vec::with_capacity(usize::from(channels)),
            peak: 0.0,
            sum_squares: 0.0,
            quiet_since: None,
            silence: Vec::new(),
            waveform: Waveform::new(),
            spectrum: SpectralAnalyzer::new(usize::from(channels), sample_rate, frames),
            rhythm: RhythmAnalyzer::new(sample_rate, channels),
            levels: Levels::new(sample_rate),
        })
    }

    /// Append interleaved PCM, with 1.0 representing full scale. No clipping is applied.
    /// Chunks can end mid-frame. The next call resumes that frame. An empty
    /// slice leaves the analyzer unchanged.
    ///
    /// # Errors
    ///
    /// A NaN or infinity returns [Error::NonFiniteSample] without consuming any
    /// of the chunk. The caller can correct the chunk and resubmit it.
    pub fn process(&mut self, mut samples: &[f32]) -> Result<(), Error> {
        if !samples.iter().all(|s| s.is_finite()) {
            return Err(Error::NonFiniteSample);
        }
        let channels = usize::from(self.channels);
        if !self.partial.is_empty() {
            let take = samples.len().min(channels - self.partial.len());
            self.partial.extend_from_slice(&samples[..take]);
            if self.partial.len() < channels {
                return Ok(());
            }
            let mut frame = std::mem::take(&mut self.partial);
            self.push_frame(&frame);
            frame.clear();
            self.partial = frame;
            samples = &samples[take..];
        }
        let mut frames = samples.chunks_exact(channels);
        for frame in &mut frames {
            self.push_frame(frame);
        }
        self.partial.extend_from_slice(frames.remainder());
        Ok(())
    }

    fn push_frame(&mut self, frame: &[f32]) {
        let mut min = frame[0];
        let mut max = frame[0];
        let mut power = 0.0;
        for &sample in frame {
            min = min.min(sample);
            max = max.max(sample);
            let square = f64::from(sample).powi(2);
            self.sum_squares += square;
            power += square;
        }
        self.levels.push(power);
        let peak = min.abs().max(max.abs());
        self.peak = self.peak.max(peak);
        if peak <= SILENCE_PEAK {
            self.quiet_since.get_or_insert(self.frames);
        } else if self.quiet_since.is_some() {
            self.end_silence();
        }
        self.waveform.push(self.frames, Envelope { min, max });
        self.rhythm.push(frame, peak, self.frames);
        self.spectrum.push(frame);
        self.frames += 1;
    }

    fn end_silence(&mut self) {
        if let Some(start) = self.quiet_since.take() {
            let minimum = u64::from(self.sample_rate).div_ceil(10);
            if self.frames - start >= minimum {
                self.silence.push(start..self.frames);
            }
        }
    }

    /// Flush the final window and consume this analyzer.
    ///
    /// # Errors
    ///
    /// Returns [Error::PartialFrame] if any channels of the final frame are
    /// missing or [Error::EmptyInput] if no samples were supplied.
    pub fn finish(mut self) -> Result<Report, Error> {
        if !self.partial.is_empty() {
            return Err(Error::PartialFrame);
        }
        if self.frames == 0 {
            return Err(Error::EmptyInput);
        }
        self.end_silence();
        let mut texture = Texture::default();
        let (spectrum, tonality) = self.spectrum.finish(self.frames, &mut texture);
        let (rhythm, attacks) = self.rhythm.finish(&spectrum, &mut texture);
        let mut report = Report {
            sample_rate: self.sample_rate,
            channels: self.channels,
            frames: self.frames,
            peak: self.peak,
            rms: (self.sum_squares / (self.frames as f64 * f64::from(self.channels))).sqrt(),
            silence: self.silence,
            waveform: self.waveform,
            spectrum,
            rhythm,
            tonality,
            texture,
            metrics: Metrics::default(),
        };
        report.metrics = self.levels.finish(&report, attacks);
        Ok(report)
    }
}
