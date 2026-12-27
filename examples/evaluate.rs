//! Batch adapter for evaluation/benchmark.py. Only WAV bytes enter the engine.
//! For each decimal byte count and newline, consume that many bytes, then emit
//! one JSON report. EOF triggers full rankings by zero-based input index.

use sonorill::{SimilarityWeights, analyze_wav, find_similar};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut tracks = BTreeMap::new();
    let mut line = String::new();
    let mut count = 0;
    while input.read_line(&mut line)? != 0 {
        let size = line.trim().parse::<u64>()?;
        line.clear();
        let mut wav = input.by_ref().take(size);
        let r = analyze_wav(&mut wav)?;
        io::copy(&mut wav, &mut io::sink())?;
        if wav.limit() != 0 {
            return Err("truncated evaluation input".into());
        }
        if let Some(features) = r.features() {
            tracks.insert(count, features);
        }
        count += 1;
        let m = &r.metrics;
        let metrics = [
            m.energy,
            m.brightness,
            m.bass,
            m.density,
            m.rhythm,
            m.dynamics,
            m.complexity,
            m.contrast,
        ];
        let bpm = r
            .rhythm
            .bpm
            .map_or_else(|| "null".into(), |x| x.to_string());
        let key = r
            .tonality
            .key
            .map_or_else(|| "null".into(), |k| format!("\"{k}\""));
        writeln!(
            output,
            "{{\"rate\":{},\"frames\":{},\"bpm\":{bpm},\"key\":{key},\"tempo_conf\":{},\"key_conf\":{},\"beats\":{:?},\"chroma\":{:?},\"metrics\":{metrics:?}}}",
            r.sample_rate,
            r.frames,
            r.rhythm.confidence,
            r.tonality.confidence,
            r.rhythm.beat_frames,
            r.tonality.chroma
        )?;
        output.flush()?;
    }

    // Rank before filtering by the evaluation split. No labels enter find_similar.
    let default = SimilarityWeights::default();
    let fixed = [
        ("default", default),
        ("arrangement", SimilarityWeights::ARRANGEMENT),
        ("performance", SimilarityWeights::PERFORMANCE),
        ("sound", SimilarityWeights::SOUND),
        ("discovery", SimilarityWeights::DISCOVERY),
        ("style", SimilarityWeights::STYLE),
        (
            "timbre_only",
            SimilarityWeights {
                timbre: 1,
                ..SimilarityWeights::ZERO
            },
        ),
        (
            "no_timbre",
            SimilarityWeights {
                timbre: 0,
                ..default
            },
        ),
        (
            "no_harmony",
            SimilarityWeights {
                harmony: 0,
                ..default
            },
        ),
        (
            "no_tempo",
            SimilarityWeights {
                tempo: 0,
                ..default
            },
        ),
        (
            "no_rhythm",
            SimilarityWeights {
                rhythm: 0,
                ..default
            },
        ),
        (
            "no_energy",
            SimilarityWeights {
                energy: 0,
                ..default
            },
        ),
        (
            "no_structure",
            SimilarityWeights {
                structure: 0,
                ..default
            },
        ),
    ];
    for query in 0..count {
        write!(output, "{{")?;
        let segment = tracks
            .get(&query)
            .map_or(default, SimilarityWeights::for_segment);
        let profiles = fixed.iter().copied().chain([("segment", segment)]);
        for (i, (name, weights)) in profiles.enumerate() {
            if i > 0 {
                write!(output, ",")?;
            }
            let hits = find_similar(&tracks, &query, count, weights);
            let order: Vec<_> = hits.iter().map(|hit| *hit.id).collect();
            write!(output, "\"{name}\":{order:?}")?;
        }
        writeln!(output, "}}")?;
    }
    Ok(())
}
