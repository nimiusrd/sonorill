//! Read one space-separated 12-bin chroma vector per line for offline scoring.
//! Output the key and confidence, with "-" for valid but ambiguous input.

use sonorill::Tonality;
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let bins = line?
            .split_whitespace()
            .map(str::parse::<f64>)
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "expected twelve chroma bins")?;
        let result = Tonality::from_chroma(bins).ok_or("invalid chroma")?;
        if let Some(key) = result.key {
            writeln!(output, "{key}\t{}", result.confidence)?;
        } else {
            writeln!(output, "-\t0")?;
        }
    }
    output.flush()?;
    Ok(())
}
