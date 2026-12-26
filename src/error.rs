use std::{fmt, io};

/// Errors from PCM analysis and the RIFF/WAVE reader.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Zero Hz, zero channels or more than 32 channels.
    InvalidFormat,
    /// No audio frames were supplied.
    EmptyInput,
    /// The stream ended between channels of one frame.
    PartialFrame,
    /// A PCM sample was NaN or infinite.
    NonFiniteSample,
    /// A key check requires two disjoint sets of four nonempty slices.
    InvalidKeyBudget,
    /// The WAV container is malformed or uses an unsupported encoding.
    Wav(&'static str),
    /// An error reading the input, including truncated WAV data.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => {
                f.write_str("expected a positive sample rate and 1 to 32 channels")
            }
            Self::EmptyInput => f.write_str("no audio frames"),
            Self::PartialFrame => f.write_str("incomplete audio frame"),
            Self::NonFiniteSample => f.write_str("non-finite PCM sample"),
            Self::InvalidKeyBudget => f.write_str(
                "each key estimate needs at least four frames and at most half the recording",
            ),
            Self::Wav(reason) => write!(f, "WAV: {reason}"),
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
