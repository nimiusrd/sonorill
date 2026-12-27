use std::io::{self, Read, Seek, SeekFrom};

use crate::{Analyzer, Error, KeyCheck, Report, Tonality, validate_format};

/// Analyze the first data chunk of a little-endian RIFF/WAVE stream.
/// The format chunk must precede the data. Supports 8/16/24/32-bit PCM
/// and 32-bit IEEE float, including their WAVE_FORMAT_EXTENSIBLE variants.
/// Reads sequentially, including from pipes. No seek or file-sized allocation.
/// Stops at the end of the first data payload. Trailing chunks are not validated.
///
/// # Errors
///
/// Returns [Error::Io] for read failures, [Error::Wav] for unsupported or
/// malformed headers, or the corresponding [Analyzer] error for invalid PCM,
/// rate, channel count, empty data or incomplete frames.
pub fn analyze_wav(mut reader: impl Read) -> Result<Report, Error> {
    let (fmt, size) = read_header(&mut reader)?;
    let width = u64::from(fmt.channels) * fmt.width as u64;
    let frames = Some(u64::from(size) / width);
    let mut analyzer = Analyzer::with_frames(fmt.rate, fmt.channels, frames)?;
    fmt.decode(reader, size, |block| analyzer.process(block))?;
    analyzer.finish()
}

/// Estimate the key of one complete WAV loop, regardless of where it starts.
///
/// This variant buffers a single cycle, up to 8,388,608 samples across all
/// channels (32 MiB decoded). Use [Tonality::from_loop] for PCM already in
/// memory, or [analyze_wav] for streaming analysis of arbitrary-length audio.
///
/// # Errors
///
/// Returns [Error::Wav] if the cycle exceeds the sample limit. Other errors
/// follow [analyze_wav] and [Tonality::from_loop].
pub fn loop_wav_key(mut reader: impl Read) -> Result<Tonality, Error> {
    let (fmt, size) = read_header(&mut reader)?;
    let samples = size as usize / fmt.width;
    if samples > 8 * 1024 * 1024 {
        return Err(Error::Wav("loop exceeds 8,388,608 decoded samples"));
    }
    let mut pcm = Vec::with_capacity(samples);
    fmt.decode(reader, size, |block| {
        pcm.extend_from_slice(block);
        Ok(())
    })?;
    Tonality::from_loop(fmt.rate, fmt.channels, &pcm)
}

/// Cross-check the key using two disjoint excerpts from a seekable WAV.
/// Each uses `seconds` seconds in total, spread over four slices. A 20-second
/// setting reads 40 seconds of audio and requires at least that much input.
/// Use [analyze_wav] for a full analysis or a non-seekable stream.
///
/// This checks the declared data extent but only decodes the selected frames.
/// An ambiguous or changing key can leave [KeyCheck::key] unset.
///
/// # Errors
///
/// Returns [Error::InvalidKeyBudget] if either estimate would contain fewer
/// than four frames or use more than half of the recording. A failed seek or
/// truncated data returns [Error::Io]. Other errors follow [analyze_wav].
///
/// # Example
///
/// ```no_run
/// # fn main() -> Result<(), sonorill::Error> {
/// let wav = std::fs::File::open("track.wav")?;
/// let check = sonorill::check_wav_key(wav, 20)?;
/// if let Some(key) = check.key() {
///     println!("{key}");
/// }
/// # Ok(())
/// # }
/// ```
pub fn check_wav_key(mut reader: impl Read + Seek, seconds: u32) -> Result<KeyCheck, Error> {
    let (fmt, size) = read_header(&mut reader)?;
    let budget = u64::from(fmt.rate) * u64::from(seconds);
    let mut analyzers = [
        Analyzer::with_frames(fmt.rate, fmt.channels, Some(budget))?,
        Analyzer::with_frames(fmt.rate, fmt.channels, Some(budget))?,
    ];
    let width = u64::from(fmt.channels) * fmt.width as u64;
    if !u64::from(size).is_multiple_of(width) {
        return Err(Error::PartialFrame);
    }
    let ranges =
        KeyCheck::ranges(u64::from(size) / width, budget).ok_or(Error::InvalidKeyBudget)?;
    let origin = reader.stream_position()?;
    let end = reader.seek(SeekFrom::End(0))?;
    if end.saturating_sub(origin) < u64::from(size) {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
    }
    // Read in file order even when the second estimate leads a quarter.
    for (a, b) in ranges[0].iter().zip(&ranges[1]) {
        let mut slices = [(0, a), (1, b)];
        slices.sort_unstable_by_key(|(_, block)| block.start);
        for (side, block) in slices {
            reader.seek(SeekFrom::Start(origin + block.start * width))?;
            // Each slice is bounded by the 32-bit RIFF data size.
            let bytes = ((block.end - block.start) * width) as u32;
            fmt.decode(&mut reader, bytes, |block| analyzers[side].process(block))?;
        }
    }
    let [a, b] = analyzers;
    Ok(KeyCheck {
        estimates: [a.finish()?.tonality, b.finish()?.tonality],
    })
}

fn read_header(mut reader: impl Read) -> Result<(Format, u32), Error> {
    let mut header = [0; 12];
    reader.read_exact(&mut header)?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Err(Error::Wav("expected a RIFF/WAVE stream"));
    }
    let mut remaining = uint32(&header[4..])
        .checked_sub(4)
        .ok_or(Error::Wav("bad RIFF size"))?;
    let mut format = None;
    while remaining >= 8 {
        let mut chunk = [0; 8];
        reader.read_exact(&mut chunk)?;
        remaining -= 8;
        let size = uint32(&chunk[4..]);
        if size > remaining {
            return Err(Error::Wav("chunk exceeds RIFF size"));
        }
        if &chunk[..4] == b"data" {
            let fmt: Format = format.ok_or(Error::Wav("missing format before data"))?;
            return Ok((fmt, size));
        }
        let mut unread = size;
        if &chunk[..4] == b"fmt " {
            if format.is_some() {
                return Err(Error::Wav("duplicate format chunk"));
            }
            let mut bytes = [0; 40];
            let count = bytes.len().min(size as usize);
            reader.read_exact(&mut bytes[..count])?;
            format = Some(Format::parse(&bytes, size)?);
            unread -= count as u32;
        }
        // RIFF chunks are padded to the next word boundary, outside their size.
        let padding = size % 2;
        remaining = remaining
            .checked_sub(size + padding)
            .ok_or(Error::Wav("bad chunk padding"))?;
        let skip = u64::from(unread + padding);
        if io::copy(&mut reader.by_ref().take(skip), &mut io::sink())? != skip {
            return Err(Error::Wav("truncated chunk"));
        }
    }
    Err(Error::Wav("missing data chunk"))
}

fn uint16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn uint32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

struct Format {
    channels: u16,
    rate: u32,
    width: usize,
    float: bool,
}

impl Format {
    fn parse(bytes: &[u8; 40], size: u32) -> Result<Self, Error> {
        if size < 16 {
            return Err(Error::Wav("short format chunk"));
        }
        let mut tag = uint16(bytes);
        let channels = uint16(&bytes[2..]);
        let rate = uint32(&bytes[4..]);
        let byte_rate = uint32(&bytes[8..]);
        let align = uint16(&bytes[12..]);
        let bits = uint16(&bytes[14..]);
        if tag == 0xfffe {
            let extra = u32::from(uint16(&bytes[16..]));
            if extra < 22 || size < 18 + extra {
                return Err(Error::Wav("short extensible format"));
            }
            // KSDATAFORMAT_SUBTYPE_PCM and IEEE_FLOAT share the same GUID suffix.
            if bytes[26..] != [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71] {
                return Err(Error::Wav("unknown subformat GUID"));
            }
            tag = uint16(&bytes[24..]);
            let valid = uint16(&bytes[18..]);
            if valid == 0 || valid > bits || (tag == 3 && valid != bits) {
                return Err(Error::Wav("invalid significant bit count"));
            }
        }
        if !matches!((tag, bits), (1, 8 | 16 | 24 | 32) | (3, 32)) {
            return Err(Error::Wav(
                "expected 8/16/24/32-bit PCM or 32-bit IEEE float",
            ));
        }
        let width = bits / 8;
        if channels.checked_mul(width) != Some(align)
            || rate.checked_mul(u32::from(align)) != Some(byte_rate)
        {
            return Err(Error::Wav("inconsistent block alignment or byte rate"));
        }
        validate_format(rate, channels)?;
        Ok(Self {
            channels,
            rate,
            width: usize::from(width),
            float: tag == 3,
        })
    }

    fn decode(
        &self,
        mut reader: impl Read,
        size: u32,
        mut consume: impl FnMut(&[f32]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let frame_bytes = self.width * usize::from(self.channels);
        let mut remaining = size as usize;
        if !remaining.is_multiple_of(frame_bytes) {
            return Err(Error::PartialFrame);
        }
        let mut bytes = [0; 16 * 1024];
        let block_bytes = bytes.len() / frame_bytes * frame_bytes;
        let mut pcm = Vec::with_capacity(block_bytes / self.width);
        while remaining > 0 {
            let count = remaining.min(block_bytes);
            reader.read_exact(&mut bytes[..count])?;
            pcm.clear();
            pcm.extend(
                bytes[..count]
                    .chunks_exact(self.width)
                    .map(|s| self.sample(s)),
            );
            consume(&pcm)?;
            remaining -= count;
        }
        Ok(())
    }

    fn sample(&self, bytes: &[u8]) -> f32 {
        match bytes {
            [a] => (f32::from(*a) - 128.0) / 128.0,
            [a, b] => f32::from(i16::from_le_bytes([*a, *b])) / 32768.0,
            [a, b, c] => (i32::from_le_bytes([0, *a, *b, *c]) >> 8) as f32 / 8_388_608.0,
            [a, b, c, d] if self.float => f32::from_le_bytes([*a, *b, *c, *d]),
            [a, b, c, d] => i32::from_le_bytes([*a, *b, *c, *d]) as f32 / 2_147_483_648.0,
            _ => unreachable!("validated WAV sample width"),
        }
    }
}
