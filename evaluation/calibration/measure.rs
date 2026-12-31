//! Uninstrumented measurements compiled against the chosen source tree.
use crate::corpus::{self, Counts};
use crate::{Analyzer, Tonality};

fn report(holdout: bool) {
    let mut totals = [Counts::default(); 3];
    let mut family = [Counts::default(); corpus::FAMILIES];
    let mut roles = [Counts::default(); 5];
    for case in corpus::cases(holdout) {
        let (rate, samples) = case.render();
        let result = Tonality::from_loop(rate, 1, &samples).unwrap();
        totals[0].add(case, result.key);
        totals[if case.short { 1 } else { 2 }].add(case, result.key);
        family[case.family].add(case, result.key);
        let role = match case.family {
            0..16 => usize::from(case.layer),
            16..32 => 2 + usize::from(case.layer),
            _ => 4,
        };
        roles[role].add(case, result.key);
    }
    println!("{}", if holdout { "validation" } else { "training" });
    for (counts, name) in totals.into_iter().zip(["all", "<8s", ">=8s"]) {
        counts.print(name);
    }
    for (counts, name) in roles
        .into_iter()
        .zip(["single", "bass", "chords", "ensemble", "pedal"])
    {
        counts.print(name);
    }
    for (i, counts) in family.into_iter().enumerate() {
        if counts.n > 0 {
            counts.print(&format!("family-{i:02}"));
        }
    }
}

fn recording(id: usize, rate: u32, samples: &[f32]) {
    let mut analyzer = Analyzer::new(rate, 1).unwrap();
    for chunk in samples.chunks(1337) {
        analyzer.process(chunk).unwrap();
    }
    let t = analyzer.finish().unwrap().tonality;
    println!(
        "{id} {rate} {} {:?} {:016x} {:?}",
        samples.len(),
        t.key,
        t.confidence.to_bits(),
        t.chroma.map(f64::to_bits)
    );
}

fn ordinary() {
    for (i, case) in corpus::cases(true).into_iter().enumerate() {
        let (rate, samples) = case.render();
        recording(i, rate, &samples);
        if case.family == 19 && !case.short {
            // Long enough to cover the recording-only progression and ending.
            let mut long = samples.repeat(4);
            let n = long.len();
            for (j, x) in long.iter_mut().enumerate() {
                *x *= (n - j) as f32 / n as f32;
            }
            recording(i + 1000, rate, &long);
        }
    }
}

pub(crate) fn run(action: &str) {
    corpus::audit();
    match action {
        "report" => {
            report(false);
            report(true);
        }
        "recordings" => ordinary(),
        _ => unreachable!(),
    }
}
