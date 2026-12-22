use sonorill::{Analyzer, BAND_EDGES_HZ, Error, Report, analyze_wav};
use std::env;
use std::f64::consts::TAU;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;

const USAGE: &str = "Usage: sonorill [--waveform] <FILE.wav | - | --demo | --demo-beats>
Analyze a WAV file or standard input (-) and write JSON to standard output.

  --waveform   Include up to 512 min/max pairs
  --demo       Analyze a synthetic 750 Hz tone with leading and trailing silence
  --demo-beats Analyze a 120 BPM click track with a 250 ms lead-in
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

// Fixed keys and finite numbers only. No file names or user text enter the JSON.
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
