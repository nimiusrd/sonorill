//! WAV collection handling and JSON output for the command-line search.

use crate::number;
use sonorill::{
    Analyzer, Error, Match, SimilarityWeights, TrackFeatures, analyze_wav, find_diverse,
    find_diverse_by_work, find_neighbors, find_neighbors_by_work, find_similar,
    find_similar_by_work,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, reason)
}

fn parse_weights(list: &str) -> io::Result<SimilarityWeights> {
    let mut weights = SimilarityWeights::ZERO;
    let mut seen = BTreeSet::new();
    for item in list.split(',') {
        let (name, value) = item
            .split_once('=')
            .ok_or_else(|| invalid("expected name=weight"))?;
        if !seen.insert(name) {
            return Err(invalid("duplicate weight"));
        }
        let field = match name {
            "timbre" => &mut weights.timbre,
            "harmony" => &mut weights.harmony,
            "tempo" => &mut weights.tempo,
            "rhythm" => &mut weights.rhythm,
            "energy" => &mut weights.energy,
            "structure" => &mut weights.structure,
            _ => return Err(invalid("unknown weight, see --help")),
        };
        *field = value
            .parse()
            .map_err(|_| invalid("expected a weight from 0 to 65535"))?;
    }
    if weights == SimilarityWeights::ZERO {
        return Err(invalid("at least one weight must be positive"));
    }
    Ok(weights)
}

enum Selection {
    Fixed(SimilarityWeights),
    Segment,
}

enum Ranking {
    Direct,
    Diverse,
    Neighbors,
}

pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), Error> {
    let mut args = args.peekable();
    let mut ranking = Ranking::Direct;
    let mut selection = None;
    let mut map_path = None;
    let mut limit = 10;
    while let Some(arg) = args.peek().and_then(|a| a.to_str()) {
        match arg {
            "--diverse" | "--neighbors" => {
                if !matches!(ranking, Ranking::Direct) {
                    return Err(invalid("specify --diverse or --neighbors only once").into());
                }
                ranking = if arg == "--diverse" {
                    Ranking::Diverse
                } else {
                    Ranking::Neighbors
                };
                args.next();
            }
            "--limit" => {
                args.next();
                limit = args
                    .next()
                    .and_then(|n| n.to_str()?.parse().ok())
                    .filter(|&n| n > 0)
                    .ok_or_else(|| invalid("expected a positive limit"))?;
            }
            "--work-map" => {
                if map_path.is_some() {
                    return Err(invalid("specify --work-map only once").into());
                }
                args.next();
                let path = args
                    .next()
                    .ok_or_else(|| invalid("expected a work map file"))?;
                map_path = Some(PathBuf::from(path));
            }
            "--weights" | "--profile" if selection.is_some() => {
                return Err(invalid("specify --profile or --weights only once").into());
            }
            "--profile" => {
                args.next();
                selection = Some(match args.next().as_deref().and_then(|s| s.to_str()) {
                    Some("balanced") => Selection::Fixed(SimilarityWeights::BALANCED),
                    Some("arrangement") => Selection::Fixed(SimilarityWeights::ARRANGEMENT),
                    Some("performance") => Selection::Fixed(SimilarityWeights::PERFORMANCE),
                    Some("sound") => Selection::Fixed(SimilarityWeights::SOUND),
                    Some("discovery") => Selection::Fixed(SimilarityWeights::DISCOVERY),
                    Some("style") => Selection::Fixed(SimilarityWeights::STYLE),
                    Some("segment") => Selection::Segment,
                    _ => {
                        return Err(invalid(
                            "expected profile balanced, arrangement, performance, sound, discovery, style or segment",
                        )
                        .into());
                    }
                });
            }
            "--weights" => {
                args.next();
                let value = args
                    .next()
                    .ok_or_else(|| invalid("expected a weight list"))?;
                selection = Some(Selection::Fixed(parse_weights(
                    value.to_str().unwrap_or(""),
                )?));
            }
            "--" => {
                args.next();
                break;
            }
            option if option.starts_with('-') => {
                return Err(invalid("unknown option, see --help").into());
            }
            _ => break,
        }
    }
    let query = args
        .next()
        .filter(|_| args.peek().is_some())
        .ok_or_else(|| {
            invalid("expected a query WAV and at least one candidate file or directory")
        })?;
    let works = map_path.as_deref().map(read_work_map).transpose()?;
    let query = fs::canonicalize(query)?;
    let seed = read_track(&query)?;
    let weights = match selection {
        Some(Selection::Fixed(weights)) => weights,
        Some(Selection::Segment) => SimilarityWeights::for_segment(&seed),
        None => SimilarityWeights::default(),
    };
    let mut tracks = BTreeMap::from([(query.clone(), seed)]);
    let mut candidates = BTreeSet::new();
    for input in args {
        collect_files(fs::canonicalize(input)?, &mut candidates)?;
    }
    candidates.remove(&query);
    for path in candidates {
        match read_track(&path) {
            Ok(track) => {
                tracks.insert(path, track);
            }
            Err(e) => eprintln!("sonorill: skipping {}: {e}", path.display()),
        }
    }
    let hits = if let Some(map) = &works {
        // A user-supplied ID must never collide with an unlisted file path.
        #[derive(PartialEq, Eq, PartialOrd, Ord)]
        enum Work<'a> {
            Id(&'a str),
            File(&'a Path),
        }
        fn lookup<'a>(map: &'a BTreeMap<PathBuf, String>) -> impl Fn(&'a PathBuf) -> Work<'a> {
            move |path| {
                map.get(path)
                    .map_or(Work::File(path), |name| Work::Id(name))
            }
        }
        match ranking {
            Ranking::Direct => find_similar_by_work(&tracks, &query, limit, weights, lookup(map)),
            Ranking::Diverse => find_diverse_by_work(&tracks, &query, limit, weights, lookup(map)),
            Ranking::Neighbors => {
                find_neighbors_by_work(&tracks, &query, limit, weights, lookup(map))
            }
        }
    } else {
        match ranking {
            Ranking::Direct => find_similar(&tracks, &query, limit, weights),
            Ranking::Diverse => find_diverse(&tracks, &query, limit, weights),
            Ranking::Neighbors => find_neighbors(&tracks, &query, limit, weights),
        }
    };
    write_results(&query, &hits)
}

// The map supplies metadata only. It never expands the search beyond the
// files and directories explicitly passed to --similar.
fn read_work_map(path: &Path) -> io::Result<BTreeMap<PathBuf, String>> {
    let data = fs::read_to_string(path)?;
    let mut lines = data.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some("work\twav") {
        return Err(invalid(
            "expected work and wav columns in a tab-separated file",
        ));
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut map = BTreeMap::new();
    for (i, row) in lines.enumerate() {
        let line = i + 2;
        let (id, wav) = row
            .split_once('\t')
            .filter(|(id, wav)| {
                !id.trim().is_empty() && !wav.trim().is_empty() && !wav.contains('\t')
            })
            .ok_or_else(|| invalid(&format!("invalid work map row on line {line}")))?;
        let file = fs::canonicalize(parent.join(wav))
            .map_err(|e| io::Error::new(e.kind(), format!("work map line {line}: {e}")))?;
        if !file.is_file() {
            return Err(invalid(&format!("expected a file on work map line {line}")));
        }
        if map.insert(file, id.to_owned()).is_some() {
            return Err(invalid(&format!("duplicate file on work map line {line}")));
        }
    }
    Ok(map)
}

// Only explicit inputs can be symlinks. Descend through real directories only.
fn collect_files(root: PathBuf, files: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    if root.is_file() {
        files.insert(root);
        return Ok(());
    }
    let mut dirs = vec![root];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
            {
                files.insert(path);
            }
        }
    }
    Ok(())
}

fn read_track(path: &Path) -> Result<TrackFeatures, Error> {
    if !path.is_file() || path.to_str().is_none() {
        return Err(invalid("expected a regular file with a UTF-8 path").into());
    }
    let report = analyze_wav(BufReader::new(File::open(path)?))?;
    report
        .features()
        .ok_or_else(|| invalid("no signal above -60 dBFS").into())
}

pub fn demo() -> Result<(), Error> {
    let mut tracks = BTreeMap::new();
    let query = PathBuf::from("220 Hz, 120 BPM");
    for (hz, bpm) in [(220, 120), (220, 122), (220, 80), (1960, 120)] {
        let mut analyzer = Analyzer::new(8000, 1)?;
        let mut beat = vec![0.0; 8000 * 60 / bpm];
        for (i, sample) in beat[..1600].iter_mut().enumerate() {
            let t = i as f64 / 8000.0;
            *sample =
                ((std::f64::consts::TAU * f64::from(hz) * t).cos() * (-10.0 * t).exp()) as f32;
        }
        for _ in 0..10 {
            analyzer.process(&beat)?;
        }
        let track = analyzer.finish()?.features().ok_or(Error::EmptyInput)?;
        tracks.insert(PathBuf::from(format!("{hz} Hz, {bpm} BPM")), track);
    }
    let hits = find_similar(&tracks, &query, 3, SimilarityWeights::default());
    write_results(&query, &hits)
}

fn write_path(out: &mut impl Write, path: &Path) -> io::Result<()> {
    write!(out, "\"")?;
    for c in path.to_string_lossy().chars() {
        match c {
            '"' | '\\' => write!(out, "\\{c}")?,
            '\0'..='\x1f' => write!(out, "\\u{:04x}", u32::from(c))?,
            _ => write!(out, "{c}")?,
        }
    }
    write!(out, "\"")
}

fn write_results(query: &Path, hits: &[Match<'_, PathBuf>]) -> Result<(), Error> {
    let mut out = BufWriter::new(io::stdout().lock());
    write!(out, "{{\n  \"query\": ")?;
    write_path(&mut out, query)?;
    write!(out, ",\n  \"matches\": [")?;
    for (i, hit) in hits.iter().enumerate() {
        if i > 0 {
            write!(out, ",")?;
        }
        write!(out, "\n    {{\"path\": ")?;
        write_path(&mut out, hit.id)?;
        let s = hit.similarity;
        write!(out, ", \"score\": {}, \"components\": {{", s.score)?;
        write!(
            out,
            "\"timbre\": {}, \"harmony\": {}, \"tempo\": {}, ",
            s.timbre,
            number(s.harmony),
            number(s.tempo)
        )?;
        write!(
            out,
            "\"rhythm\": {}, \"energy\": {}, \"structure\": {}}}}}",
            s.rhythm, s.energy, s.structure
        )?;
    }
    writeln!(out, "\n  ]\n}}")?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_paths_escape_quotes_backslashes_and_control_characters() {
        let mut out = Vec::new();
        write_path(&mut out, Path::new("音\"\\\t\n.wav")).unwrap();
        assert_eq!(out, "\"音\\\"\\\\\\u0009\\u000a.wav\"".as_bytes());
    }
}
