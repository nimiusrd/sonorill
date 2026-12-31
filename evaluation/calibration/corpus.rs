//! Deterministic, original scale-degree exercises. No samples, scores or files.
use crate::{Key, Mode, PITCH_CLASSES};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

// Eight pulses. 0 = tonic, 2 = third, 4 = fifth. HARMONY names chord roots.
// Repeated chord roots sustain. PEDAL has no third, sixth or seventh.
const LINE: [&str; 16] = [
    "02420140", "00245420", "04213020", "02465320", "02052410", "04124200", "02342140", "02164020",
    "02405420", "04205210", "00542320", "01342020", "01204320", "06240420", "02041230", "03542010",
];
const HARMONY: [&str; 16] = [
    "00334400", "00553344", "00221540", "00305440", "00514400", "03354200", "00235540", "00524140",
    "00342240", "05403140", "00314200", "02534400", "01005440", "02405340", "00530410", "00354100",
];
const PEDAL: [&str; 8] = [
    "04013400", "00430140", "01304040", "00414030", "03041400", "01443000", "00304100", "04100340",
];
pub const TRAIN: usize = 3;
pub const FAMILIES: usize = 40;

#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub family: usize,
    pub tonic: usize,
    pub mode: Option<Mode>,
    pub short: bool,
    pub layer: bool,
}

impl Case {
    pub fn fold(self) -> usize {
        self.family % 4
    }
    fn cell(self) -> &'static str {
        match self.family {
            0..16 => LINE[self.family],
            16..32 => HARMONY[self.family - 16],
            _ => PEDAL[self.family - 32],
        }
    }

    fn variant(self) -> usize {
        let id = self.family * 4 + 2 * usize::from(self.layer) + usize::from(self.short);
        (Random(0x4465_6772_6565_0000 ^ id as u64).next() >> 36) as usize
    }

    fn bpm(self) -> u32 {
        let tempos = if self.short {
            [62, 72, 92, 115, 138, 164]
        } else {
            [72, 84, 90, 100, 112, 120]
        };
        tempos[self.variant() % tempos.len()]
    }

    fn degree(self, d: usize) -> i32 {
        let scale = if self.mode == Some(Mode::Minor) {
            [0, 2, 3, 5, 7, 8, 10]
        } else {
            [0, 2, 4, 5, 7, 9, 11]
        };
        scale[d % 7] + (d / 7) as i32 * 12
    }

    // Short and long versions stretch the same exercise. A change of key
    // moves every voice; all 12 keys share the same rhythm and sound design.
    pub fn render(self) -> (u32, Vec<f32>) {
        let style = self.variant();
        let rate = [11025, 16000, 22050][style % 3];
        let beats = if self.short { 8 } else { 16 };
        let frames = (rate * beats * 60 / self.bpm()) as usize;
        assert_eq!(frames < rate as usize * 8, self.short);
        let mut pcm = vec![0.0; frames];
        let degrees = digits(self.cell());
        let root = 48 + self.tonic as i32;
        let mut i = 0;
        while i < 8 {
            let d = degrees[i];
            let mut next = i + 1;
            if (16..32).contains(&self.family) {
                while next < 8 && degrees[next] == d {
                    next += 1;
                }
            }
            let samples = &mut pcm[frames * i / 8..frames * next / 8];
            let accent = if d == 0 {
                1.0
            } else {
                [0.61, 0.8, 0.94][(i + style) % 3]
            };
            let play = |out: &mut [f32], note: i32, level: f64, patch: usize| {
                tone(
                    out,
                    rate,
                    note,
                    level * accent,
                    patch,
                    (i + style) as i32 % 7 - 3,
                );
            };
            let degree = self.degree(d);
            match self.family {
                0..16 => {
                    let base = if self.layer { root - 12 } else { root + 12 };
                    play(samples, base + degree, 0.55, style % 4);
                }
                16..32 => {
                    let bass = root + degree - if degree > 5 { 12 } else { 0 };
                    let raised = d == 4 && self.mode == Some(Mode::Minor) && style % 2 == 0;
                    for voice in 0..3 {
                        let interval = self.degree(d + 2 * voice) - degree;
                        let up = if self.layer { 12 } else { 0 };
                        let note = bass + up + interval + i32::from(raised && voice == 1);
                        play(samples, note, [0.22, 0.16, 0.19][voice], style % 4);
                    }
                    if self.layer {
                        let weight = [0.13, 0.24, 0.39, 0.50][style % 4];
                        play(samples, bass, weight, 1);
                        let middle = samples.len() / 2;
                        let color = if d == 0 && style % 3 == 0 { 5 } else { d + 2 };
                        let upper = root + 12 + self.degree(color) + i32::from(raised);
                        play(&mut samples[middle..], upper, 0.14, 3);
                    }
                }
                _ => {
                    play(samples, root + degree + 12, 0.26, style % 4);
                    play(samples, root - 12, 0.43, 1);
                    if self.layer {
                        play(samples, root + 7, 0.18, 2);
                    }
                }
            }
            i = next;
        }
        if self.layer && self.family >= 16 {
            // A short percussive attack and filtered ambience vary peak coverage.
            let mut rng = Random(0x7269_6C6C_0000_0000 ^ style as u64);
            let delay = (rate as usize * (24 + style % 53)) / 1000;
            let noise = [0.025, 0.065, 0.14, 0.24, 0.35][self.family % 5];
            for j in 0..frames {
                let age = (8 * j % frames) as f64 / frames as f64;
                let level = noise * (0.28 + (1.0 - age * 4.0).max(0.0));
                let echo = if j < delay {
                    0.0
                } else {
                    pcm[j - delay] * 0.23
                };
                let random = (rng.next() >> 32) as f64 / 2_147_483_648.0 - 1.0;
                pcm[j] += (level * random) as f32 + echo;
            }
        }
        let peak = pcm.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(peak.is_finite() && peak > 0.0);
        for x in &mut pcm {
            *x *= 0.85 / peak;
        }
        (rate, pcm)
    }
}

fn digits(cell: &str) -> [usize; 8] {
    assert_eq!(cell.len(), 8);
    std::array::from_fn(|i| usize::from(cell.as_bytes()[i] - b'0'))
}

fn tone(out: &mut [f32], rate: u32, note: i32, level: f64, patch: usize, cents: i32) {
    let hz = 440.0 * ((f64::from(note - 69) + f64::from(cents) / 100.0) / 12.0).exp2();
    let colors = [
        [1., 0., 0., 0., 0.],
        [1., 0.52, 0.26, 0.12, 0.06],
        [1., 0.07, 0.74, 0.05, 0.43],
        [1., 0.81, 0.51, 0.31, 0.19],
    ][patch];
    let n = out.len();
    for (h, amp) in colors.into_iter().enumerate() {
        let f = hz * (h + 1) as f64;
        if amp == 0.0 || f * 2.0 >= f64::from(rate) {
            continue;
        }
        let step = TAU * f / f64::from(rate);
        let (s, c) = step.sin_cos();
        let (mut a, mut b) = (0.0, 1.0);
        let mut volume = level * amp;
        let decay = (-[0.1, 0.9, 0.35, 2.8][patch] * (h + 1) as f64 / n as f64).exp();
        for (j, x) in out.iter_mut().enumerate() {
            let ramp = (j.min(n - 1 - j) as f64 * 100.0 / f64::from(rate)).min(1.0);
            *x += (volume * ramp * a) as f32;
            (a, b) = (a * c + b * s, b * c - a * s);
            volume *= decay;
        }
    }
}

pub struct Random(pub u64);
impl Random {
    // SplitMix64. The same integer stream on every target.
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
}

pub fn cases(holdout: bool) -> Vec<Case> {
    let mut cases = Vec::new();
    for family in 0..FAMILIES {
        if (family % 4 == TRAIN) != holdout {
            continue;
        }
        let modes = if family >= 32 {
            &[None][..]
        } else {
            &[Some(Mode::Major), Some(Mode::Minor)][..]
        };
        for &mode in modes {
            for tonic in 0..12 {
                for short in [false, true] {
                    for layer in [false, true] {
                        cases.push(Case {
                            family,
                            mode,
                            tonic,
                            short,
                            layer,
                        });
                    }
                }
            }
        }
    }
    cases
}

// Cyclic differences remove transposition and choice of origin. With
// constant pulse grids this also ignores tempo, octave, and patch.
pub fn audit() {
    let mut ids = BTreeSet::new();
    for cell in LINE.iter().chain(&HARMONY).chain(&PEDAL) {
        let d = digits(cell);
        assert!(d.iter().all(|&n| n < 7));
        let sig = (0..8)
            .map(|i| {
                std::array::from_fn::<_, 8, _>(|j| (d[(i + j + 1) % 8] + 7 - d[(i + j) % 8]) % 7)
            })
            .min()
            .unwrap();
        assert!(ids.insert(sig), "repeated family {cell}");
    }
    assert_eq!(ids.len(), FAMILIES);
    let mut pitches = BTreeMap::new();
    for (holdout, size) in [(false, 2592), (true, 864)] {
        let group = cases(holdout);
        assert_eq!(group.len(), size);
        assert!(group.iter().all(|case| (case.fold() == TRAIN) == holdout));
        for case in group {
            let d = digits(case.cell());
            // A diatonic rewrite could still produce identical sounding
            // semitone steps. Check those too across both modes and splits.
            let notes = d.map(|n| case.degree(n));
            let signature = (0..8)
                .map(|i| {
                    std::array::from_fn::<_, 8, _>(|j| {
                        (notes[(i + j + 1) % 8] - notes[(i + j) % 8]).rem_euclid(12)
                    })
                })
                .min()
                .unwrap();
            let owner = pitches.entry(signature).or_insert(case.family);
            assert_eq!(*owner, case.family, "duplicate semitone sequence");
            assert!(d.contains(&0) && d.contains(&4));
            if case.family < 16 {
                assert!(d.contains(&2));
            }
            if case.mode.is_none() {
                assert!(d.iter().all(|&x| [0, 1, 3, 4].contains(&x)));
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub n: i64,
    pub tonic: i64,
    pub unknown: i64,
    pub modes: [i64; 2],
    pub exact: [i64; 2],
    pub relative: i64,
    pub parallel: i64,
}

impl Counts {
    pub fn add(&mut self, case: Case, key: Option<Key>) {
        self.n += 1;
        let minor = usize::from(case.mode == Some(Mode::Minor));
        self.modes[minor] += i64::from(case.mode.is_some());
        let Some(key) = key else {
            self.unknown += 1;
            return;
        };
        let root = key.tonic == PITCH_CLASSES[case.tonic];
        self.tonic += i64::from(root);
        if let Some(mode) = case.mode {
            self.exact[minor] += i64::from(root && key.mode == mode);
            self.parallel += i64::from(root && key.mode != mode);
            let rival = (case.tonic + [9, 3][minor]) % 12;
            self.relative += i64::from(key.tonic == PITCH_CLASSES[rival] && key.mode != mode);
        }
    }

    pub fn labelled(self) -> i64 {
        self.modes.iter().sum()
    }
    pub fn correct(self) -> i64 {
        self.exact.iter().sum()
    }

    pub fn print(self, label: &str) {
        println!(
            "{label} n={} root={} unknown={} labelled={} exact={} major={}/{} minor={}/{} relative={} parallel={}",
            self.n,
            self.tonic,
            self.unknown,
            self.labelled(),
            self.correct(),
            self.exact[0],
            self.modes[0],
            self.exact[1],
            self.modes[1],
            self.relative,
            self.parallel
        );
    }
}

// Theory-only contracts, all training-side. The two registers and all
// voicings of a contract stay together. No holdout uses these exercises.
pub fn anchors() -> Vec<(Key, u32, Vec<f32>)> {
    let mut controls = Vec::new();
    for (root, rate) in [(50, 16000), (57, 12000)] {
        for (mode, third, sixth) in [(Mode::Major, 4, 9), (Mode::Minor, 3, 8)] {
            let major = mode == Mode::Major;
            let key = Key {
                tonic: PITCH_CLASSES[root as usize % 12],
                mode,
            };
            let mut add = |chords: &[&[i32]], pulses: usize| {
                let n = (rate as usize * pulses) / 6;
                let mut pcm = vec![0.; chords.len() * n];
                for (notes, part) in chords.iter().zip(pcm.chunks_exact_mut(n)) {
                    for note in *notes {
                        tone(part, rate, root + note, 0.75 / notes.len() as f64, 0, 0);
                    }
                }
                controls.push((key, rate, pcm));
            };
            // Bass distinguishes a sixth chord from a minor seventh.
            add(&[&[0, third, 7, if major { 9 } else { 10 }]], 7);
            // A tonic triad and two extensions, including a rival upper triad.
            add(
                &[if major {
                    &[0, 4, 7, 10, 21]
                } else {
                    &[0, 3, 7, 9, 14]
                }],
                8,
            );
            add(&[&[0, third, 7], &[0, third, 7, 10]], 5);
            // A clearly articulated third against a borrowed sixth.
            add(&[&[0, 7], &[0, 7], &[0, 17 - sixth], &[0, third]], 2);
            // Two tonic attacks in a pentatonic line.
            if major {
                add(&[&[0], &[9], &[7], &[4], &[2], &[0]], 2);
                add(&[&[0, 4, 7], &[-7, -3, 0], &[-3, 0, 4], &[-5, -1, 2]], 3);
            } else {
                add(&[&[0], &[10], &[7], &[5], &[3], &[0]], 2);
                add(&[&[0, 3, 7], &[-7, -4, 0], &[-4, 0, 3], &[-5, -2, 2]], 3);
            }
        }
    }
    controls
}
