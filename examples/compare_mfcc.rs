//! Compare supplied MFCC statistics without audio, names or labels.
//! Read a count and that many lines of 19 means followed by 19 standard
//! deviations. Each remaining line is a query ID and candidate IDs.

use sonorill::{MFCC_COUNT, Mfcc};
use std::io::{self, BufRead, Write};

fn distances(a: &Mfcc, b: &Mfcc) -> [f64; 3] {
    let mut squared = 0.0;
    let mut absolute = 0.0;
    for (x, y) in a
        .mean()
        .iter()
        .chain(a.std_dev())
        .zip(b.mean().iter().chain(b.std_dev()))
    {
        let delta = f64::from(*x) - f64::from(*y);
        squared += delta * delta;
        absolute += delta.abs();
    }
    [squared, absolute, -a.similarity(b)]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = io::stdin().lock().lines();
    let mut output = io::stdout().lock();
    let count = input.next().ok_or("missing count")??.parse::<usize>()?;
    let mut tracks = Vec::new();
    for _ in 0..count {
        let values = input
            .next()
            .ok_or("missing statistics")??
            .split_whitespace()
            .map(str::parse::<f32>)
            .collect::<Result<Vec<_>, _>>()?;
        if values.len() != 2 * MFCC_COUNT {
            return Err("expected means followed by deviations".into());
        }
        let (mean, dev) = values.split_at(MFCC_COUNT);
        tracks
            .push(Mfcc::from_stats(mean.try_into()?, dev.try_into()?).ok_or("invalid statistics")?);
    }
    for line in input {
        let line = line?;
        let mut indices = line.split_whitespace().map(str::parse::<usize>);
        let query = indices.next().ok_or("missing query")??;
        let a = tracks.get(query).ok_or("unknown query")?;
        let mut scores = Vec::new();
        for index in indices {
            let id = index?;
            let b = tracks.get(id).ok_or("unknown candidate")?;
            scores.push((id, distances(a, b)));
        }
        write!(output, "{{")?;
        for (i, method) in ["euclidean", "manhattan", "sonorill"].iter().enumerate() {
            scores.sort_unstable_by(|(j, x), (k, y)| x[i].total_cmp(&y[i]).then(j.cmp(k)));
            let order: Vec<_> = scores.iter().map(|(id, _)| id).collect();
            if i != 0 {
                write!(output, ",")?;
            }
            write!(output, "\"{method}\":{order:?}")?;
        }
        writeln!(output, "}}")?;
        output.flush()?;
    }
    Ok(())
}
