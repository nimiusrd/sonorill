//! Compiled inside a temporary copy of tonality. This module can see
//! private accumulators without a feature, public API or release dependency.
use super::*;
use crate::corpus::{self, Case, Counts, TRAIN};
use crate::space::{self, FRONTS, Params, WIDTHS};
use std::cell::{Cell, RefCell};

#[cfg(calibration_v2)]
#[path = "contracts.rs"]
mod contracts;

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
fn dominant(seconds: f64, level: f64, ending: bool) -> bool {
    let mut signal = ChromaAccumulator::new(KeyProfile::Loop);
    // C and G share six notes. Give them equal root counts and a stronger
    // G bass, then add a concurrent open fifth on C.
    signal.roots = [6., 0., 3., 0., 4., 1., 1., 6., 0., 3., 0., 3.];
    signal.bass = [2., 0., 1., 0., 0., 2., 0., 5., 0., 0., 0., 0.];
    if ending {
        signal.ending = signal.roots;
    }
    let total = signal.roots.iter().sum::<f64>();
    let mut probe = Input {
        chroma: signal.roots.map(|x| x / total),
        signal,
        seconds,
    };
    if probe.predict().map(|(key, _)| key.tonic) != Some("G") {
        return false;
    }
    let mut open = [0.0; 12];
    open[0] = level;
    open[7] = open[0];
    probe.signal.partial.add(open, 1.0);
    probe.predict().map(|(key, _)| key)
        == Some(Key {
            tonic: "C",
            mode: Mode::Major,
        })
}

fn mixed_thirds(root: usize, seconds: f64, clear: f64, diffuse: f64, positive: bool) -> bool {
    // Mixed thirds over one bass. Resolving fewer peaks can switch the
    // mode, without moving the root or raising confidence.
    let mut chroma = [6., 0., 0., 1., 2., 0., 0., 4., 0., 0., 3., 0.].map(|x| x / 16.);
    let mut signal = ChromaAccumulator::new(KeyProfile::Loop);
    chroma.rotate_right(root);
    signal.bass[root] = 1.;
    signal.roots = chroma.map(|x| x * x);
    signal.partial.cardinality[5] = 1.;
    let mut mixed = Input {
        signal,
        chroma,
        seconds,
    };
    mixed.signal.partial.pitched = clear;
    let Some((a, high)) = mixed.predict() else {
        return false;
    };
    mixed.signal.partial.pitched = diffuse;
    let Some((b, low)) = mixed.predict() else {
        return false;
    };
    a.tonic == PITCH_CLASSES[root]
        && b.tonic == PITCH_CLASSES[root]
        && a.mode == Mode::Major
        && b.mode == Mode::Minor
        && low <= high
        && (!positive || low > 0.0)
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
// Conditions are checked in order and never add points to the score.
enum Check {
    Votes(fn() -> bool),
    Audio(Option<Key>, Vec<Input>),
}

impl Check {
    fn audio(target: Option<Key>, rate: u32, pcm: &[f32]) -> Self {
        Self::Audio(target, prepare(rate, pcm))
    }

    fn accepts(&self, front: usize) -> bool {
        match self {
            Self::Votes(test) => test(),
            Self::Audio(target, inputs) => inputs[front].predict().map(|(key, _)| key) == *target,
        }
    }
}

type Gate = (&'static str, Check);

#[cfg(calibration_v2)]
fn loop_votes(signal: &ChromaAccumulator) -> [f64; 12] {
    Evidence {
        signal,
        seconds: 30.0,
        profile: KeyProfile::Loop,
    }
    .tonic_support(&[0.0; 12])
}

// Mirror loop_tonics_combine_bass_and_triad_support_in_every_transposition.
// Use the actual candidate's vote, including clipping and pair support.
#[cfg(calibration_v2)]
fn triad_votes() -> bool {
    let mut ok = true;
    for i in 0..12 {
        let pitch = |n: usize| (i + n) % 12;
        let mut signal = ChromaAccumulator::default();
        signal.bass[i] = 1.0;
        signal.bass[pitch(7)] = 1.0;
        ok &= loop_votes(&signal) == [0.0; 12];
        signal.roots[i] = 1.0;
        signal.roots[pitch(7)] = 1.0;
        signal.roots[pitch(3)] = 1.0;
        let minor = loop_votes(&signal);
        ok &= minor[i] == params().tonic_limit;
        ok &= minor[i] > minor[pitch(7)];
        ok &= minor[pitch(3)] < 0.0;
        signal.roots.swap(pitch(3), pitch(4));
        signal.ending[pitch(7)] = 100.0;
        signal.bass = signal.bass.map(|x| x * 4.0);
        ok &= loop_votes(&signal) == minor;
    }
    ok
}

fn requirements() -> Vec<Gate> {
    let mut gates = vec![
        #[cfg(calibration_v2)]
        ("triad", Check::Votes(triad_votes)),
        (
            "dominant-v1",
            Check::Votes(|| dominant(16., 1. / 7., false)),
        ),
        (
            "mixed-v1",
            Check::Votes(|| mixed_thirds(0, 3., 2. / 3., 1. / 3., false)),
        ),
    ];
    for (i, (key, rate, samples)) in corpus::anchors().into_iter().enumerate() {
        let name = ["relative", "extended", "seventh", "sixth", "line", "scale"][i % 6];
        gates.push((name, Check::audio(Some(key), rate, &samples)));
    }
    #[cfg(calibration_v2)]
    contracts::extend(&mut gates);
    gates
}

#[cfg(calibration_v2)]
pub(crate) fn audit_gates() {
    let gates = requirements();
    assert_eq!(gates[0].0, "triad");
    assert_eq!(gates.len(), 11 + 24 + 127);
    assert_eq!(
        gates
            .iter()
            .filter(|(_, gate)| matches!(gate, Check::Audio(..)))
            .count(),
        151
    );
    assert_eq!(FRONTS, 60);
    assert_eq!(space::TRIALS, 1 << 20);
}

fn evaluate(id: u64, gates: &[Gate], data: &[Exercise]) -> Result<(i64, FoldScores), usize> {
    let p = space::draw(id);
    CURRENT.set(p);
    let front = p.front();
    for (i, (_, check)) in gates.iter().enumerate() {
        if !check.accepts(front) {
            return Err(i);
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
    Ok((q.iter().sum::<i64>() + q.iter().min().unwrap(), scores))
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
    #[cfg(not(calibration_v2))]
    corpus::audit();
    let gates = requirements();
    let cases = corpus::cases(false);
    assert_eq!(cases.len(), 2592);
    assert!(cases.iter().all(|case| case.fold() < TRAIN));
    eprintln!(
        "Preparing {} training cases and {} theory checks",
        cases.len(),
        gates
            .iter()
            .filter(|(_, c)| matches!(c, Check::Audio(..)))
            .count()
    );
    let parity_front = |i: usize| (i / 4) % FRONTS;
    assert!((0..FRONTS).all(|n| (0..cases.len()).any(|i| parity_front(i) == n)));
    let data: Vec<_> = parallel(workers, |worker| {
        let mut batch = Vec::new();
        for (i, &case) in cases.iter().enumerate().skip(worker).step_by(workers) {
            let (rate, samples) = case.render();
            let inputs = prepare(rate, &samples);
            // Include every front-end setting in the parity checks.
            let front = parity_front(i);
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
    // A serial, ungated draw for every ID, before any candidate tests.
    // In v2 compare every field with the independently scheduled drawing.
    #[cfg(calibration_v2)]
    let reference: Vec<_> = (0..space::TRIALS).map(space::draw).collect();
    let results = parallel(workers, |worker| {
        let mut histogram = vec![0_u64; gates.len() + 1];
        let mut best = None;
        for id in (worker as u64..space::TRIALS).step_by(workers) {
            match evaluate(id, &gates, &data) {
                Ok((score, _)) => {
                    histogram[gates.len()] += 1;
                    best = best.max(Some((score, std::cmp::Reverse(id))));
                }
                Err(first) => histogram[first] += 1,
            }
            #[cfg(calibration_v2)]
            assert!(params() == reference[id as usize], "draw {id} changed");
        }
        (histogram, best)
    });
    let counts: Vec<u64> = (0..=gates.len())
        .map(|i| results.iter().map(|x| x.0[i]).sum())
        .collect();
    assert_eq!(counts.iter().sum::<u64>(), space::TRIALS);
    let eligible = counts[gates.len()];
    #[cfg(calibration_v2)]
    {
        let mut totals = std::collections::BTreeMap::new();
        for ((name, _), &count) in gates.iter().zip(&counts) {
            *totals.entry(name).or_insert(0u64) += count;
        }
        eprintln!("first_by_gate={:?}", &counts[..gates.len()]);
        eprintln!(
            "serial_draws={} fronts={FRONTS} triad_pass={} first_rejections={totals:?} eligible={eligible}",
            reference.len(),
            space::TRIALS - counts[0]
        );
    }
    let (score, std::cmp::Reverse(id)) = results
        .into_iter()
        .filter_map(|x| x.1)
        .max()
        .expect("no eligible proposal; stop without validation");
    let p = space::draw(id);
    let (replay, groups) = evaluate(id, &gates, &data).unwrap();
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
    #[cfg(calibration_v2)]
    eprintln!("winner_parity={}", data.len());
    print!("{}", p.source());
}
