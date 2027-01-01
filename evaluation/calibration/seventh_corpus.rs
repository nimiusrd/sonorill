//! Original 19-pulse exercises for issue #10. See seventh-plan.md.
use super::*;

const CELLS: [&str; 36] = [
    "0413013134101304043",
    "0313034014103143404",
    "0410303410304014041",
    "0101340143410134131",
    "0341403404131043131",
    "0141013103031410434",
    "0431343104143043403",
    "0304310343140343413",
    "0401301303041034301",
    "0341043014030401031",
    "0141013401304314341",
    "0431010104043413104",
    "0343101401431340313",
    "0301010313403434304",
    "0343401310431014043",
    "0140101434314314341",
    "0342405634262635601",
    "0460356302520430513",
    "0424230603450254212",
    "0101430464301314253",
    "0640612531404564203",
    "0314353263052434313",
    "0460604610351324635",
    "0201503406213506212",
    "0310104104031343101",
    "0340314141341343031",
    "0404130104304303431",
    "0430313414310413104",
    "0140130314304141401",
    "0130341034303141314",
    "0340131404143031013",
    "0104134131313043101",
    "0404104314034340141",
    "0304101414140140343",
    "0403030103141401404",
    "0103103143103040414",
];

#[derive(Clone, Copy)]
pub struct Exercise {
    pub case: Case,
    pub variant: usize,
}

fn task(family: usize) -> (&'static str, usize) {
    match family {
        0..16 => ("parallel", 120),
        16..24 => ("relative", 2),
        24..28 => ("harmonic", 8),
        28..32 => ("mixed", 8),
        32..36 => ("open", 8),
        _ => unreachable!(),
    }
}

pub fn cases(reserved: bool) -> Vec<Exercise> {
    let mut out = Vec::with_capacity(48000);
    for family in (usize::from(reserved)..36).step_by(2) {
        let modes = if family < 28 {
            &[Some(Mode::Major), Some(Mode::Minor)][..]
        } else {
            &[None][..]
        };
        for &mode in modes {
            for tonic in 0..12 {
                for short in [true, false] {
                    let case = Case {
                        family,
                        tonic,
                        mode,
                        short,
                        layer: false,
                    };
                    for variant in 0..task(family).1 {
                        out.push(Exercise { case, variant });
                    }
                }
            }
        }
    }
    out
}

impl Exercise {
    pub fn id(self) -> String {
        let c = self.case;
        let mode = c
            .mode
            .map_or("root", |m| if m == Mode::Major { "M" } else { "m" });
        let length = if c.short { "short" } else { "long" };
        format!(
            "{}-{:02}/{}/{mode}/{length}/{}",
            task(c.family).0,
            c.family,
            c.tonic,
            self.variant
        )
    }

    fn timing(self) -> (u32, usize) {
        let style = self.case.family / 2;
        let rate = [11025, 16000][style % 2];
        let (subdivision, bpm) = if self.case.short {
            (2, [76, 88, 102, 124][style % 4])
        } else {
            (1, [96, 108, 118, 132][style % 4])
        };
        let frames = rate * 19 * 60 / (subdivision * bpm);
        assert_eq!(frames < rate * 8, self.case.short);
        (rate, frames as usize)
    }

    // Compare every no-seventh case with both partner waveforms. A
    // different peak normalization would invalidate the paired comparison.
    pub fn verify_pair(self, rate: u32, pcm: &[f32]) {
        if self.case.family >= 16 || self.variant % 3 != 0 {
            return;
        }
        let offset = (Random(0x5365_7665_6e74_6831 ^ self.case.family as u64).next() % 19) as usize;
        let i = (10 + 19 - offset) % 19;
        let start = i * pcm.len() / 19;
        let end = (i + 1) * pcm.len() / 19;
        let mut last = pcm[start..end].to_vec();
        for step in [1, 2] {
            let (hz, other) = Self {
                variant: self.variant + step,
                ..self
            }
            .render();
            assert_eq!((hz, other.len()), (rate, pcm.len()));
            assert_eq!(&pcm[..start], &other[..start]);
            assert_eq!(&pcm[end..], &other[end..]);
            assert_ne!(&other[start..end], &pcm[start..end]);
            assert_ne!(&other[start..end], &last);
            last.copy_from_slice(&other[start..end]);
        }
    }

    pub fn render(self) -> (u32, Vec<f32>) {
        let c = self.case;
        let v = self.variant;
        let (rate, frames) = self.timing();
        let mut out = vec![0.; frames];
        let root = 48 + c.tonic as i32;
        let style = c.family / 2;
        let patch = [1, 3, 0, 2][style % 4];
        let offset = (Random(0x5365_7665_6e74_6831 ^ c.family as u64).next() % 19) as usize;
        let cell = CELLS[c.family];
        assert_eq!(cell.len(), 19);
        for (i, b) in cell.bytes().enumerate() {
            let part = &mut out[i * frames / 19..(i + 1) * frames / 19];
            let note =
                |p: &mut [f32], pitch, amp, color| tone(p, rate, root + pitch, amp, color, 0);
            let j = (i + offset) % 19;
            let high = 12 + c.degree(usize::from(b - b'0'));
            let third = c.degree(2) + 12 * (style / 2 % 2) as i32;
            let q = part.len() / 4;
            match c.family {
                0..16 => {
                    // The least significant digit changes only the seventh.
                    // The bass and fifth bracket a broken third without overlapping it.
                    let attack = j == 1 || (v / 30 % 2 == 1 && matches!(j, 7 | 15));
                    let bass = (style / 2) % 2;
                    let fifth = [3, 0, 1][style % 3];
                    if attack && v >= 60 {
                        note(&mut part[..q], -12, 0.33, bass);
                        note(&mut part[3 * q..], 7, 0.19, fifth);
                    } else {
                        note(part, -12, 0.33, bass);
                        note(part, 7, 0.19, fifth);
                    }
                    note(part, high, 0.16, patch);
                    if attack {
                        note(&mut part[q..3 * q], third, [0.16, 0.32][v / 15 % 2], patch);
                    }
                    let sixth = v / 3 % 5;
                    if sixth != 0 && matches!(j, 5 | 13) {
                        note(
                            part,
                            if sixth <= 2 { 20 } else { 21 },
                            [0.29, 0.15][sixth % 2],
                            patch,
                        );
                    }
                    if j == 10 && v % 3 != 0 {
                        note(part, 10, [0., 0.13, 0.26][v % 3], 1);
                    }
                }
                16..24 => {
                    let home = j * [1, 4, 7, 9][style % 4] % 19 < 10;
                    let degree = if home {
                        0
                    } else if c.mode == Some(Mode::Minor) {
                        2
                    } else {
                        5
                    };
                    note(
                        part,
                        c.degree(degree) - 12,
                        if home { 0.35 } else { 0.24 },
                        v,
                    );
                    for n in [0, 2, 4] {
                        note(part, c.degree(degree + n), 0.18, patch);
                    }
                    note(part, high, [0.15, 0.26][v], 1);
                }
                _ => {
                    // Controls also include a flat sixth and optionally a flat seventh.
                    // Open v=0..3: no third, v=4..7: fifth harmonic but no played third.
                    let harmonic = c.family < 28 || (c.family >= 32 && v >= 4);
                    note(
                        part,
                        -12,
                        if c.family >= 32 && v & 2 != 0 {
                            0.47
                        } else {
                            0.35
                        },
                        if harmonic { 2 } else { 0 },
                    );
                    note(part, 7, 0.2, 0);
                    note(part, high, 0.17, 0);
                    if matches!(j, 5 | 13) {
                        note(part, 20, 0.23, 0);
                    }
                    if j == 10 && v & 1 != 0 {
                        note(part, 10, 0.22, 1);
                    }
                    if c.family < 28 && (j == 1 || (v & 4 != 0 && matches!(j, 7 | 15))) {
                        note(&mut part[q..3 * q], third, [0.16, 0.32][v / 2 % 2], 1);
                    }
                    if (28..32).contains(&c.family) && matches!(j, 1 | 15) {
                        let pitch = if (j == 1) == (v & 4 == 0) { 4 } else { 3 };
                        note(
                            &mut part[q..3 * q],
                            pitch,
                            if j == 1 { 0.3 } else { [0.17, 0.31][v / 2 % 2] },
                            0,
                        );
                    }
                }
            }
        }
        // Never normalize individual variants to different peaks.
        for x in &mut out {
            *x *= 0.22;
            assert!(x.is_finite() && x.abs() < 1.);
        }
        (rate, out)
    }
}

pub fn audit() {
    let mut signatures = BTreeMap::new();
    for (i, cell) in CELLS.iter().enumerate() {
        assert_eq!(cell.len(), 19);
        let degrees: Vec<_> = cell.bytes().map(|b| usize::from(b - b'0')).collect();
        if !(16..24).contains(&i) {
            assert!(degrees.iter().all(|n| [0, 1, 3, 4].contains(n)));
        }
        // A nonconstant sequence of 19 nonzero steps has prime period 19.
        // No old pattern has as many transitions.
        for (m, scale) in [
            (7, [0, 1, 2, 3, 4, 5, 6]),
            (12, [0, 2, 4, 5, 7, 9, 11]),
            (12, [0, 2, 3, 5, 7, 8, 10]),
        ] {
            let steps: Vec<_> = (0..19)
                .map(|j| {
                    let d: i32 = scale[degrees[(j + 1) % 19]] - scale[degrees[j]];
                    d.rem_euclid(m)
                })
                .collect();
            assert!(!steps.contains(&0));
            assert!(steps.iter().any(|&x| x != steps[0]));
            for j in 0..19 {
                let mut key = steps.clone();
                key.rotate_left(j);
                assert_eq!(*signatures.entry((m, key)).or_insert(i), i);
            }
        }
    }
    for reserved in [false, true] {
        let mut ids = BTreeSet::new();
        for x in cases(reserved) {
            x.timing();
            assert_eq!(x.case.family % 2, usize::from(reserved));
            assert_eq!(x.case.mode.is_none(), x.case.family >= 28);
            assert!(ids.insert(x.id()));
        }
        assert_eq!(ids.len(), 48000);
    }
}
