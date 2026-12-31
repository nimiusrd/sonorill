//! Compiled inside a temporary copy of tonality. This module can see
//! private accumulators without a feature, public API or release dependency.
use super::*;
use crate::corpus::{self, Case, Counts, TRAIN};
use crate::space::{self, FRONTS, Params, WIDTHS};
use std::cell::{Cell, RefCell};

thread_local! {
    static CURRENT: Cell<Params> = Cell::new(Params::default());
    static TAP: RefCell<Option<Windows>> = const { RefCell::new(None) };
}

#[inline(always)]
pub(super) fn params() -> Params {
    CURRENT.get()
}

#[derive(Default)]
struct Windows {
    bins: Vec<(Vec<f64>, f64, bool)>,
    power: Option<f64>,
}

pub(super) fn capture(power: &[f64], hz: f64, dense: bool) -> bool {
    TAP.with_borrow_mut(|tap| {
        if let Some(tap) = tap {
            tap.bins.push((power.to_vec(), hz, dense));
            return true;
        }
        false
    })
}

pub(super) fn reference(power: f64) {
    TAP.with_borrow_mut(|tap| {
        if let Some(tap) = tap {
            assert!(tap.power.replace(power).is_none());
        }
    });
}

struct Input {
    signal: ChromaAccumulator,
    chroma: [f64; 12],
    seconds: f64,
}

impl Input {
    fn predict(&self) -> Option<(Key, f64)> {
        estimate_key(
            &self.chroma,
            Some(Evidence {
                signal: &self.signal,
                seconds: self.seconds,
                profile: KeyProfile::Loop,
            }),
        )
    }
}

// Never cache PCM or load a saved feature. Capture one synthetic waveform's
// FFT windows before the peak floor, then replay the production accumulators.
// Retain only the sufficient statistics entering estimate_key for this run.
fn prepare(rate: u32, samples: &[f32]) -> Vec<Input> {
    TAP.set(Some(Windows::default()));
    Tonality::from_loop(rate, 1, samples).unwrap();
    let tap = TAP.take().unwrap();
    let seconds = samples.len() as f64 / f64::from(rate);
    assert!(seconds >= 0.2);
    let mut inputs = Vec::with_capacity(FRONTS);
    for first in (0..FRONTS).step_by(WIDTHS) {
        CURRENT.set(Params::default().with_front(first));
        let mut base = ChromaAccumulator::new(KeyProfile::Loop);
        let mut extra = ChromaAccumulator::new(KeyProfile::Loop);
        for (power, hz, dense) in &tap.bins {
            let out = if *dense { &mut extra } else { &mut base };
            out.add_window(power, *hz, *dense);
        }
        // No exercise reaches an early duration/power rejection.
        assert!(base.peak_power >= 0.001 * tap.power.unwrap());
        assert!(base.weights.iter().sum::<f64>() > 0.0);
        for index in first..first + WIDTHS {
            CURRENT.set(Params::default().with_front(index));
            let mut signal = base.clone();
            let weight = KeyProfile::Loop.short_weight(seconds);
            if weight > 0.0 {
                signal.blend(&extra, weight);
            }
            signal.peaks = Vec::new();
            let total = signal.weights.iter().sum::<f64>();
            assert!(total > 0.0);
            let chroma = signal.weights.map(|x| x / total);
            inputs.push(Input {
                signal,
                seconds,
                chroma,
            });
        }
    }
    inputs
}

fn check(rate: u32, samples: &[f32], input: &Input, p: Params) {
    CURRENT.set(p);
    let direct = Tonality::from_loop(rate, 1, samples).unwrap();
    let cached = input.predict();
    assert_eq!(direct.key, cached.map(|(key, _)| key));
    assert_eq!(
        direct.confidence.to_bits(),
        cached.map_or(0.0, |(_, v)| v).to_bits()
    );
}

// Algebraic probes, in scale degrees and integer voice counts. They check
// directions of evidence, never an expected numerical score or coefficient.
fn directions() -> bool {
    let mut signal = ChromaAccumulator::new(KeyProfile::Loop);
    // C and G share six notes. Give them equal root counts and a stronger
    // G bass, then add a concurrent open fifth on C.
    signal.roots = [6., 0., 3., 0., 4., 1., 1., 6., 0., 3., 0., 3.];
    signal.bass = [2., 0., 1., 0., 0., 2., 0., 5., 0., 0., 0., 0.];
    let total = signal.roots.iter().sum::<f64>();
    let mut probe = Input {
        chroma: signal.roots.map(|x| x / total),
        signal,
        seconds: 16.0,
    };
    if probe.predict().map(|(key, _)| key.tonic) != Some("G") {
        return false;
    }
    let mut open = [0.0; 12];
    open[0] = 1.0 / 7.0;
    open[7] = open[0];
    probe.signal.partial.add(open, 1.0);
    if probe.predict().map(|(key, _)| key)
        != Some(Key {
            tonic: "C",
            mode: Mode::Major,
        })
    {
        return false;
    }

    // Mixed thirds over one bass. Resolving fewer peaks can switch the
    // mode, without moving the root or raising confidence.
    let chroma = [6., 0., 0., 1., 2., 0., 0., 4., 0., 0., 3., 0.].map(|x| x / 16.);
    let mut signal = ChromaAccumulator::new(KeyProfile::Loop);
    signal.bass[0] = 1.;
    signal.roots = chroma.map(|x| x * x);
    signal.partial.cardinality[5] = 1.;
    let mut mixed = Input {
        signal,
        chroma,
        seconds: 3.0,
    };
    mixed.signal.partial.pitched = 2. / 3.;
    let Some((a, high)) = mixed.predict() else {
        return false;
    };
    mixed.signal.partial.pitched = 1. / 3.;
    let Some((b, low)) = mixed.predict() else {
        return false;
    };
    a.tonic == "C"
        && b.tonic == "C"
        && a.mode == Mode::Major
        && b.mode == Mode::Minor
        && low <= high
}

fn rate(n: i64, total: i64) -> i64 {
    1_000_000 * n / total
}

fn quality([all, short]: [Counts; 2]) -> i64 {
    let n = all.labelled();
    let weak = rate(all.exact[0], all.modes[0]).min(rate(all.exact[1], all.modes[1]));
    4 * rate(all.tonic, all.n)
        + 4 * rate(all.correct(), n)
        + 2 * weak
        + rate(short.tonic, short.n)
        + rate(short.correct(), short.labelled())
        - rate(all.unknown, all.n)
        - rate(all.relative, n)
        - rate(all.parallel, n)
}

type FoldScores = [[Counts; 2]; TRAIN];
struct Exercise {
    case: Case,
    inputs: Vec<Input>,
}
struct Anchor {
    target: Key,
    inputs: Vec<Input>,
}

fn evaluate(id: u64, anchors: &[Anchor], data: &[Exercise]) -> Option<(i64, FoldScores)> {
    let p = space::draw(id);
    CURRENT.set(p);
    if !directions() {
        return None;
    }
    let front = p.front();
    for anchor in anchors {
        let (key, _) = anchor.inputs[front].predict()?;
        if key != anchor.target {
            return None;
        }
    }
    let mut scores = FoldScores::default();
    for Exercise { case, inputs } in data {
        let pred = inputs[front].predict().map(|(key, _)| key);
        let group = &mut scores[case.fold()];
        group[0].add(*case, pred);
        if case.short {
            group[1].add(*case, pred);
        }
    }
    let q = scores.map(quality);
    Some((q.iter().sum::<i64>() + q.iter().min().unwrap(), scores))
}

fn parallel<T: Send>(workers: usize, run: impl Fn(usize) -> T + Sync) -> Vec<T> {
    std::thread::scope(|scope| {
        let run = &run;
        let handles: Vec<_> = (0..workers)
            .map(|index| scope.spawn(move || run(index)))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

pub(crate) fn search(workers: usize) {
    corpus::audit();
    let anchors: Vec<_> = corpus::anchors()
        .into_iter()
        .map(|(target, rate, samples)| Anchor {
            target,
            inputs: prepare(rate, &samples),
        })
        .collect();
    let cases = corpus::cases(false);
    eprintln!(
        "Preparing {} training cases and {} theory checks",
        cases.len(),
        anchors.len()
    );
    let data: Vec<_> = parallel(workers, |worker| {
        let mut batch = Vec::new();
        for (i, &case) in cases.iter().enumerate().skip(worker).step_by(workers) {
            let (rate, samples) = case.render();
            let inputs = prepare(rate, &samples);
            // Include every front-end setting in the parity checks.
            let front = (i / 4) % FRONTS;
            check(
                rate,
                &samples,
                &inputs[front],
                space::draw(i as u64).with_front(front),
            );
            batch.push(Exercise { case, inputs });
        }
        batch
    })
    .into_iter()
    .flatten()
    .collect();
    eprintln!("Checking {} seeded draws", space::TRIALS);
    let results = parallel(workers, |worker| {
        let mut eligible = 0_u64;
        let mut best = None;
        for id in (worker as u64..space::TRIALS).step_by(workers) {
            if let Some((score, _)) = evaluate(id, &anchors, &data) {
                eligible += 1;
                best = best.max(Some((score, std::cmp::Reverse(id))));
            }
        }
        (eligible, best)
    });
    let eligible = results.iter().map(|x| x.0).sum::<u64>();
    let (score, std::cmp::Reverse(id)) = results
        .into_iter()
        .filter_map(|x| x.1)
        .max()
        .expect("no eligible proposal; stop without validation");
    let p = space::draw(id);
    let (replay, groups) = evaluate(id, &anchors, &data).unwrap();
    assert_eq!(score, replay);
    eprintln!(
        "seed={:#x} eligible={eligible} trial={id} score={score} folds={:?}",
        space::SEED,
        groups.map(quality)
    );
    parallel(workers, |worker| {
        for Exercise { case, inputs } in data.iter().skip(worker).step_by(workers) {
            let (rate, samples) = case.render();
            check(rate, &samples, &inputs[p.front()], p);
        }
    });
    print!("{}", p.source());
}
