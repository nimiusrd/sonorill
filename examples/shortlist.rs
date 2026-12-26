//! Top-five evaluation on restricted galleries. Read decimal WAV byte counts
//! and bytes, then a zero count. Each subsequent line specifies the query
//! index followed by eligible candidate indices. Labels stay with Python.

use sonorill::{SimilarityWeights, analyze_wav, find_diverse, find_similar};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut features = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        input.read_line(&mut line)?;
        let size = line.trim().parse::<u64>()?;
        if size == 0 {
            break;
        }
        let mut wav = input.by_ref().take(size);
        features.push(analyze_wav(&mut wav)?.features());
        io::copy(&mut wav, &mut io::sink())?;
        if wav.limit() != 0 {
            return Err("truncated evaluation input".into());
        }
    }
    for line in input.lines() {
        let ids = line?
            .split_whitespace()
            .map(str::parse::<usize>)
            .collect::<Result<Vec<_>, _>>()?;
        let query = ids.first().ok_or("missing query")?;
        let mut tracks = BTreeMap::new();
        for id in &ids {
            if let Some(track) = features.get(*id).ok_or("invalid track index")? {
                tracks.insert(*id, *track);
            }
        }
        write!(output, "{{")?;
        for (i, (name, weights)) in [
            ("default", SimilarityWeights::BALANCED),
            ("sound", SimilarityWeights::SOUND),
            ("style", SimilarityWeights::STYLE),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                write!(output, ",")?;
            }
            let ordinary = find_similar(&tracks, query, 5, weights);
            let diverse = find_diverse(&tracks, query, 5, weights);
            let a: Vec<_> = ordinary.iter().map(|hit| *hit.id).collect();
            let b: Vec<_> = diverse.iter().map(|hit| *hit.id).collect();
            write!(output, "\"{name}\":[{a:?},{b:?}]")?;
        }
        writeln!(output, "}}")?;
        output.flush()?;
    }
    Ok(())
}
