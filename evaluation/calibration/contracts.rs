//! Additional v2 checks for existing loop behaviour. No scores or reference weights.
use super::*;

pub(super) fn extend(gates: &mut Vec<Gate>) {
    gates.extend([
        ("dominant", Check::Votes(|| dominant(30., 0.125, true))),
        (
            "mixed",
            Check::Votes(|| (0..12).all(|i| mixed_thirds(i, 4., 0.75, 0.25, true))),
        ),
        (
            "ending",
            Check::Votes(|| {
                let mut signal = ChromaAccumulator::default();
                signal.ending[7] = 1.0;
                let mut chroma = [0.0; 12];
                chroma[0] = 0.5;
                chroma[2] = 0.25;
                chroma[7] = 0.25;
                Evidence {
                    signal: &signal,
                    seconds: 30.,
                    profile: KeyProfile::Loop,
                }
                .tonic_support(&chroma)
                    == [0.; 12]
            }),
        ),
        ("pairs", Check::Votes(pairs)),
        ("conflict", Check::Votes(conflict)),
        ("bounds", Check::Votes(bounds)),
        ("chords", Check::Votes(chords)),
        ("clear-third", Check::Votes(clear_third)),
    ]);
    mono(gates);
}

fn pairs() -> bool {
    let p = params();
    PartialChords::default().loop_support() == [0.; 12]
        && (0..12).all(|i| {
            let fifth = (i + 7) % 12;
            let at = |coverage, weight| {
                let mut signal = PartialChords::default();
                let mut peaks = [0.; 12];
                peaks[i] = coverage / 2.;
                peaks[fifth] = coverage / 2.;
                signal.add(peaks, weight);
                signal.loop_support()
            };
            let full = at(p.pair_start, 2.);
            full[i] == p.pair_limit
                && full[fifth] == -p.pair_limit
                && at((p.pair_start + p.pair_end) / 2., 1.) == full.map(|x| 0.5 * x)
                && at(p.pair_end, 1.) == [0.; 12]
        })
}

fn conflict() -> bool {
    let support = |coverage, flat| {
        let mut signal = ChromaAccumulator::default();
        signal.bass[0] = 1.;
        signal.partial.cardinality[3] = 1.;
        signal.partial.pitched = coverage;
        let c = [
            0.5 - flat,
            0.,
            0.,
            0.0625,
            0.1875,
            0.,
            0.,
            0.25,
            0.,
            0.,
            flat,
            0.,
        ];
        Evidence {
            signal: &signal,
            seconds: 4.,
            profile: KeyProfile::Loop,
        }
        .parallel_support(&c, 0)
    };
    let p = params();
    support(p.mode_start, 0.) == 0.
        && support(p.mode_start, 0.1) < 0.
        && support(p.mode_end, 0.1) == 0.
}

fn bounds() -> bool {
    let limit = params().relative_limit;
    let width = 1. / params().scale_slope;
    let at = |tonic, relative, outside| {
        let mut signal = ChromaAccumulator::default();
        signal.bass[0] = tonic;
        signal.bass[9] = relative;
        signal.loop_evidence(&[
            0.5 - outside,
            outside,
            0.,
            0.,
            0.25,
            0.,
            0.,
            0.,
            0.,
            0.25,
            0.,
            0.,
        ])
    };
    at(0., 0., 0.) == [0.; 12]
        && at(1., 0., 0.)[0] == limit
        && (at(1., 0., width / 2.)[0] - limit / 2.).abs() < 1e-12
        && at(1., 0., 1.5 * width)[0] == 0.
        && at(1., 1., 0.)[0] == 0.
        && at(0., 1., 0.)[0] == -limit
}

fn chords() -> bool {
    let mut signal = ChromaAccumulator::default();
    let mut scale = [0.; 12];
    for i in [0, 2, 4, 5, 7, 9, 11] {
        scale[i] = 1. / 7.;
    }
    for i in [0, 9, 7] {
        signal.bass[i] = 1.;
    }
    signal.partial.cardinality[1] = 1.;
    let single = signal.loop_evidence(&scale)[0];
    signal.partial.cardinality[3] = 1.;
    let chord = signal.loop_evidence(&scale)[0];
    scale[0] += scale[11];
    scale[11] = 0.;
    let p = params();
    let vote = (p.chord_weight * p.relative_gain / 6.).min(p.relative_limit);
    single == 0.
        && vote > 0.
        && (chord - vote).abs() < 1e-12
        && signal.loop_evidence(&scale)[0] == 0.
}

fn clear_third() -> bool {
    let p = params();
    let clear = p.third_floor;
    let seventh = p.seventh_floor;
    [3, 4].into_iter().all(|third| {
        let adjust = |amount, flat, vote: f64| {
            let mut c = [0.; 12];
            c[0] = 0.5;
            c[third] = amount;
            c[7] = 0.5 - amount - flat;
            c[10] = flat;
            let (mut maj, mut min) = ([0.; 12], [0.; 12]);
            ChromaAccumulator::default().refine_loop(&c, &mut maj, &mut min);
            maj[0] == -min[0] && min[0] == vote
        };
        adjust(0., 0., 0.)
            && adjust(0., 2. * seventh, p.seventh_limit)
            && adjust(clear / 2., seventh / 2., p.seventh_limit / 4.)
            && adjust(clear, 2. * seventh, 0.)
    })
}

// Only the mono key / abstention portion of tests/tonality.rs. The actual
// integration tests, including rotations and public chroma, run after lock.
fn mono(gates: &mut Vec<Gate>) {
    const RATE: u32 = 11_025;
    let tones = |root: i32, notes: &[i32], n: usize| {
        let hz: Vec<_> = notes
            .iter()
            .map(|&note| 440. * 2_f64.powf(f64::from(root + note - 69) / 12.))
            .collect();
        (0..n)
            .map(|i| {
                let phase = std::f64::consts::TAU * i as f64 / f64::from(RATE);
                let x = hz.iter().map(|h| (phase * h).sin()).sum::<f64>() / hz.len() as f64;
                x as f32 * (i.min(n - 1 - i) as f32 / 110.25).min(1.)
            })
            .collect::<Vec<f32>>()
    };
    let mut add =
        |name, target, samples: Vec<_>| gates.push((name, Check::audio(target, RATE, &samples)));
    for (i, &tonic) in PITCH_CLASSES.iter().enumerate() {
        let c = 48 + i as i32;
        for (mode, third, sixth, extensions, line, scale) in [
            (
                Mode::Major,
                4,
                8,
                [0, 4, 7, 10, 21],
                [0, 2, 4, 7, 9, 0],
                [[0, 4, 7], [-5, -1, 2], [-3, 0, 4], [-7, -3, 0]],
            ),
            (
                Mode::Minor,
                3,
                9,
                [0, 3, 7, 9, 14],
                [0, 3, 5, 7, 10, 0],
                [[0, 3, 7], [-5, -2, 2], [-4, 0, 3], [-7, -4, 0]],
            ),
        ] {
            let key = Some(Key { tonic, mode });
            let (chord, target) = if mode == Mode::Major {
                ([0, 4, 7, 9], key)
            } else {
                (
                    [-3, 0, 4, 7],
                    Some(Key {
                        tonic: PITCH_CLASSES[(i + 9) % 12],
                        mode,
                    }),
                )
            };
            add("pcm-relative", target, tones(c, &chord, 11025));
            add("pcm-extended", key, tones(c, &extensions, 11025));
            let mut parallel = tones(c, &[0, third, 7, 10], 11025);
            parallel.extend(tones(c, &[0, third, 7], 11025));
            add("pcm-parallel", key, parallel);
            if i == 0 {
                let mut exposed = tones(c, &[0, 7], 7350);
                exposed.extend(tones(c, &[third, 0], 3675));
                exposed.extend(tones(c, &[sixth, 0], 3675));
                for gain in [1., 0.125] {
                    add("pcm-sixth", key, exposed.iter().map(|s| s * gain).collect());
                }
            }
            add(
                "pcm-line",
                key,
                line.iter().flat_map(|&n| tones(c, &[n], 3675)).collect(),
            );
            add(
                "pcm-scale",
                key,
                scale
                    .iter()
                    .flat_map(|notes| tones(c, notes, 5512))
                    .collect(),
            );
        }
    }
    for notes in [&[0, 7][..], &[0, 2, 7], &[0, 3, 6, 9]] {
        let mut pcm = tones(48, notes, 11025);
        pcm[0] = 1.;
        add("pcm-ambiguous", None, pcm);
    }
}
