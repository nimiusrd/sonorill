mod search;

use sonorill::{
    Analyzer, BAND_EDGES_HZ, Error, Key, PITCH_CLASSES, Report, Tonality, analyze_wav,
    check_wav_key, loop_wav_key,
};
use std::env;
use std::f64::consts::TAU;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;

const USAGE: &str =
    "Usage: sonorill [--waveform] <FILE.wav | - | --demo | --demo-beats | --demo-key>
       sonorill --loop-key <FILE.wav | ->
       sonorill --check-key SECONDS FILE.wav
       sonorill --similar [--diverse | --neighbors] [--limit N] [--work-map FILE] [--profile NAME | --weights LIST] QUERY.wav FILE_OR_DIR...
       sonorill --demo-similar
Analyze a WAV file or standard input (-) and write JSON to standard output.

  --loop-key   Analyze one complete cycle (up to 8,388,608 PCM samples)
  --check-key  Compare two disjoint estimates, each using SECONDS across four slices
  --similar    Rank WAV files, searching directories recursively
  --diverse    Keep the closest match first, then favor less redundant tracks
  --neighbors  Rerank up to 48 matches by shared neighbors, keeping pair scores
  --work-map FILE  Exclude the query work and keep one hit per other work (TSV with work and wav)
  --limit N    Return at most N matches (default 10)
  --profile    Choose balanced (default), arrangement, performance, sound, discovery, style or segment
  --weights    Set relative weights, e.g. tempo=3,timbre=1 (others zero)
               Defaults: timbre=35,harmony=15,tempo=10,rhythm=10,energy=10,structure=20
  --demo-similar  Compare four synthetic tracks
  --waveform   Include up to 512 min/max pairs
  --demo       Analyze a synthetic 750 Hz tone with leading and trailing silence
  --demo-beats Analyze a 120 BPM click track with a 250 ms lead-in
  --demo-key   Analyze a C major chord progression (C, F, G, C)
  -h, --help   Show this help
  -V, --version  Show the version";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sonorill: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Error> {
    let mut args = env::args_os().skip(1).peekable();
    if args.next_if(|a| a == "--loop-key").is_some() {
        let path = args.next().filter(|_| args.len() == 0).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected --loop-key FILE.wav or --loop-key -",
            )
        })?;
        let result = if path == "-" {
            loop_wav_key(io::stdin().lock())?
        } else {
            loop_wav_key(BufReader::new(File::open(path)?))?
        };
        let mut out = io::stdout().lock();
        writeln!(out, "{{")?;
        write_tonality(&mut out, &result)?;
        return Ok(writeln!(out, "\n}}")?);
    }
    if args.next_if(|a| a == "--check-key").is_some() {
        return check_key(args);
    }
    if args.next_if(|a| a == "--similar").is_some() {
        return search::run(args);
    }
    if args.len() == 1 && args.next_if(|a| a == "--demo-similar").is_some() {
        return search::demo();
    }
    let waveform = args.next_if(|a| a == "--waveform").is_some();
    let literal = args.next_if(|a| a == "--").is_some();
    let Some(input) = args.next().filter(|_| args.len() == 0) else {
        eprintln!("{USAGE}");
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "expected one input").into());
    };

    let report = match input.to_str().filter(|_| !literal) {
        Some("-h" | "--help") => return Ok(writeln!(io::stdout(), "{USAGE}")?),
        Some("-V" | "--version") => {
            return Ok(writeln!(
                io::stdout(),
                "sonorill {}",
                env!("CARGO_PKG_VERSION")
            )?);
        }
        Some("--demo") => demo()?,
        Some("--demo-beats") => demo_beats()?,
        Some("--demo-key") => demo_key()?,
        Some("-") => analyze_wav(io::stdin().lock())?,
        Some(arg) if arg.starts_with('-') => {
            return Err(
                io::Error::new(io::ErrorKind::InvalidInput, "unknown option, see --help").into(),
            );
        }
        _ => analyze_wav(BufReader::new(File::open(input)?))?,
    };

    let mut stdout = BufWriter::new(io::stdout().lock());
    write_report(&mut stdout, &report, waveform)?;
    stdout.flush()?;
    Ok(())
}

fn check_key(mut args: impl ExactSizeIterator<Item = std::ffi::OsString>) -> Result<(), Error> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected --check-key SECONDS FILE.wav with positive whole seconds and a seekable file",
        )
    };
    let seconds = args
        .next()
        .and_then(|v| v.to_str()?.parse::<u32>().ok())
        .filter(|&v| v > 0)
        .ok_or_else(invalid)?;
    let path = args
        .next()
        .filter(|v| v != "-" && args.len() == 0)
        .ok_or_else(invalid)?;
    let result = check_wav_key(BufReader::new(File::open(path)?), seconds)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{{")?;
    writeln!(out, "  \"key\": {},", key_json(result.key()))?;
    writeln!(out, "  \"seconds_per_estimate\": {seconds},")?;
    write!(out, "  \"estimates\": ")?;
    array(
        &mut out,
        result.estimates.iter().map(|t| {
            format!(
                "{{\"key\": {}, \"key_confidence\": {}}}",
                key_json(t.key),
                t.confidence
            )
        }),
    )?;
    writeln!(out, "\n}}")?;
    Ok(())
}

fn demo() -> Result<Report, Error> {
    let mut analyzer = Analyzer::new(48_000, 1)?;
    let silence = [0.0; 1200];
    let cycle: Vec<_> = (0..64)
        .map(|i| (0.5 * (TAU * f64::from(i) / 64.0).cos()) as f32)
        .collect();
    for _ in 0..10 {
        analyzer.process(&silence)?;
    }
    for _ in 0..750 {
        analyzer.process(&cycle)?;
    }
    for _ in 0..10 {
        analyzer.process(&silence)?;
    }
    analyzer.finish()
}

fn demo_beats() -> Result<Report, Error> {
    let mut analyzer = Analyzer::new(48_000, 1)?;
    let mut beat = vec![0.0; 24_000];
    for (i, sample) in beat[..480].iter_mut().enumerate() {
        let t = i as f64 / 48_000.0;
        *sample = ((TAU * 1_000.0 * t).cos() * (-500.0 * t).exp()) as f32;
    }
    analyzer.process(&beat[12_000..])?;
    for _ in 0..12 {
        analyzer.process(&beat)?;
    }
    analyzer.finish()
}

fn demo_key() -> Result<Report, Error> {
    let mut analyzer = Analyzer::new(48_000, 1)?;
    let mut chord = vec![0.0; 24_000];
    for root in [60, 65, 67, 60] {
        let frequencies = [root, root + 4, root + 7]
            .map(|note| 440.0 * 2.0_f64.powf(f64::from(note - 69) / 12.0));
        for (i, sample) in chord.iter_mut().enumerate() {
            let t = i as f64 / 48_000.0;
            *sample = (frequencies
                .iter()
                .map(|hz| (TAU * hz * t).sin())
                .sum::<f64>()
                / 3.0) as f32;
        }
        analyzer.process(&chord)?;
    }
    analyzer.finish()
}

fn number(value: Option<f64>) -> String {
    value.map_or_else(|| "null".into(), |v| v.to_string())
}

fn array(
    out: &mut impl Write,
    items: impl Iterator<Item = impl std::fmt::Display>,
) -> io::Result<()> {
    write!(out, "[")?;
    for (i, item) in items.enumerate() {
        if i > 0 {
            write!(out, ", ")?;
        }
        write!(out, "{item}")?;
    }
    write!(out, "]")
}

fn key_json(key: Option<Key>) -> String {
    key.map_or_else(|| "null".into(), |k| format!("\"{k}\""))
}

// All strings are built from fixed labels. No file names or user text enter the JSON.
fn write_tonality(out: &mut impl Write, t: &Tonality) -> io::Result<()> {
    write!(out, "  \"chroma_labels\": ")?;
    array(out, PITCH_CLASSES.iter().map(|name| format!("\"{name}\"")))?;
    write!(out, ",\n  \"chroma\": ")?;
    array(out, t.chroma.iter())?;
    writeln!(out, ",")?;
    writeln!(out, "  \"key\": {},", key_json(t.key))?;
    write!(out, "  \"key_confidence\": {}", t.confidence)
}

fn write_report(out: &mut impl Write, r: &Report, waveform: bool) -> io::Result<()> {
    writeln!(out, "{{")?;
    writeln!(out, "  \"sample_rate\": {},", r.sample_rate)?;
    writeln!(out, "  \"channels\": {},", r.channels)?;
    writeln!(out, "  \"frames\": {},", r.frames)?;
    writeln!(out, "  \"duration_seconds\": {},", r.duration_seconds())?;
    writeln!(out, "  \"peak\": {},", r.peak)?;
    writeln!(out, "  \"rms\": {},", r.rms)?;
    writeln!(out, "  \"peak_dbfs\": {},", number(r.peak_dbfs()))?;
    writeln!(out, "  \"rms_dbfs\": {},", number(r.rms_dbfs()))?;
    writeln!(out, "  \"bpm\": {},", number(r.rhythm.bpm))?;
    writeln!(out, "  \"tempo_confidence\": {},", r.rhythm.confidence)?;
    write!(out, "  \"beat_frames\": ")?;
    array(out, r.rhythm.beat_frames.iter())?;
    writeln!(out, ",")?;
    write_tonality(out, &r.tonality)?;
    writeln!(out, ",")?;
    let m = &r.metrics;
    writeln!(out, "  \"metrics\": {{")?;
    writeln!(out, "    \"energy\": {},", m.energy)?;
    writeln!(out, "    \"brightness\": {},", m.brightness)?;
    writeln!(out, "    \"bass\": {},", m.bass)?;
    writeln!(out, "    \"density\": {},", m.density)?;
    writeln!(out, "    \"rhythm\": {},", m.rhythm)?;
    writeln!(out, "    \"dynamics\": {},", m.dynamics)?;
    writeln!(out, "    \"complexity\": {},", m.complexity)?;
    writeln!(out, "    \"contrast\": {}", m.contrast)?;
    writeln!(out, "  }},")?;
    write!(out, "  \"level_contour\": ")?;
    array(out, m.level_contour.iter())?;
    writeln!(out, ",")?;
    write!(out, "  \"silence_frames\": ")?;
    array(
        out,
        r.silence
            .iter()
            .map(|s| format!("[{}, {}]", s.start, s.end)),
    )?;
    writeln!(out, ",")?;
    if waveform {
        writeln!(out, "  \"frames_per_bin\": {},", r.waveform.frames_per_bin)?;
        write!(out, "  \"waveform\": ")?;
        array(
            out,
            r.waveform
                .bins
                .iter()
                .map(|b| format!("[{}, {}]", b.min, b.max)),
        )?;
        writeln!(out, ",")?;
    }
    writeln!(
        out,
        "  \"dominant_hz\": {},",
        number(r.spectrum.dominant_hz)
    )?;
    writeln!(
        out,
        "  \"centroid_hz\": {},",
        number(r.spectrum.centroid_hz)
    )?;
    write!(out, "  \"band_edges_hz\": ")?;
    array(out, BAND_EDGES_HZ.iter())?;
    write!(out, ",\n  \"band_power\": ")?;
    array(out, r.spectrum.band_power.iter())?;
    writeln!(out, "\n}}")
}
