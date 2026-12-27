//! Analyze each WAV once, then search the same collection with two profiles.

use sonorill::{SimilarityWeights, analyze_wav, find_similar};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let usage = "usage: catalog QUERY.wav CANDIDATE.wav ...";
    let query = paths.next().filter(|_| paths.len() > 0).ok_or(usage)?;
    let query = query.canonicalize()?;
    let mut tracks = BTreeMap::new();
    for path in std::iter::once(query.clone()).chain(paths) {
        let id = path.canonicalize()?;
        if tracks.contains_key(&id) {
            continue;
        }
        let report = analyze_wav(BufReader::new(File::open(&id)?))?;
        if let Some(features) = report.features() {
            tracks.insert(id, features);
        } else if id == query {
            return Err("query is too quiet to compare".into());
        }
    }

    for (label, weights) in [
        ("Sound", SimilarityWeights::SOUND),
        ("Discovery", SimilarityWeights::DISCOVERY),
    ] {
        println!("{label}");
        for hit in find_similar(&tracks, &query, 5, weights) {
            println!("  {:.3}  {}", hit.similarity.score, hit.id.display());
        }
    }
    Ok(())
}
