//! Original 17-pulse exercises for issue #8. See margin-plan.md.
use super::*;

const CELLS: [&str; 36] = [
    "03403104040140414",
    "04310303101034101",
    "03030340141340401",
    "01013014313404343",
    "03040313034143401",
    "01303010410143434",
    "01013141040143401",
    "01014141041430413",
    "04040131041314303",
    "01410340301043414",
    "01014104310431401",
    "04031013430340101",
    "01313141310430303",
    "04340413103404304",
    "03014343030340103",
    "04040313030134301",
    "04312424053201454",
    "01540230201345145",
    "03142513252320242",
    "04235140512505434",
    "02101452414315312",
    "05342410420243541",
    "01325345201354315",
    "02152014054543034",
    "04301434310434014",
    "01304341430401043",
    "01340103404134103",
    "04303434313140141",
    "04010341304343141",
    "04104043134014301",
    "04140140340143031",
    "04103430410431043",
    "04030414313010304",
    "03134041314041414",
    "03414141430434301",
    "04140434301414313",
];

#[derive(Clone, Copy)]
pub struct Exercise {
    pub case: Case,
    pub variant: usize,
}

fn task(i: usize) -> (&'static str, usize) {
    match i {
        0..16 => ("parallel", 32),
        16..24 => ("relative", 2),
        24..28 => ("harmonic", 4),
        28..32 => ("mixed", 4),
        32..36 => ("open", 2),
        _ => unreachable!(),
    }
}

pub fn cases(reserved: bool) -> Vec<Exercise> {
    let mut out = Vec::new();
    for family in (usize::from(reserved)..CELLS.len()).step_by(2) {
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
        let (pulses_per_beat, bpm) = if self.case.short {
            (2, [70, 81, 95, 106][style % 4])
        } else {
            (1, [90, 100, 114, 125][style % 4])
        };
        let frames = rate * 17 * 60 / (pulses_per_beat * bpm);
        assert_eq!(frames < rate * 8, self.case.short);
        (rate, frames as usize)
    }

    pub fn render(self) -> (u32, Vec<f32>) {
        let c = self.case;
        let v = self.variant;
        let (rate, frames) = self.timing();
        let mut out = vec![0.; frames];
        let root = 48 + c.tonic as i32;
        let style = c.family / 2;
        let patch = [0, 1, 3, 2][style % 4];
        let offset = (Random(0x4d61_7267_696e_3137 ^ c.family as u64).next() % 17) as usize;
        let cell = CELLS[c.family];
        assert_eq!(cell.len(), 17);
        for (i, b) in cell.bytes().enumerate() {
            let part = &mut out[i * frames / 17..(i + 1) * frames / 17];
            let note =
                |p: &mut [f32], pitch, amp, color| tone(p, rate, root + pitch, amp, color, 0);
            let j = (i + offset) % 17;
            let high = 12 + c.degree(usize::from(b - b'0'));
            let minor = c.mode == Some(Mode::Minor);
            let third = c.degree(2) + 12 * (style / 2 % 2) as i32;
            let attack = j == 2 || (v & 1 != 0 && matches!(j, 6 | 13));
            let level = if v & 2 == 0 { 0.18 } else { 0.34 };
            match c.family {
                0..16 => {
                    // The third always lasts half a pulse. In the broken
                    // version the bass ends before it and the fifth follows.
                    let q = part.len() / 4;
                    let bass = (style / 2) % 2;
                    let fifth = [0, 1, 3][style % 3];
                    if attack && v & 16 != 0 {
                        note(&mut part[..q], -12, 0.32, bass);
                        note(&mut part[3 * q..], 7, 0.22, fifth);
                    } else {
                        note(part, -12, 0.32, bass);
                        note(part, 7, 0.22, fifth);
                    }
                    note(part, high, 0.17, patch);
                    if attack {
                        note(&mut part[q..3 * q], third, level, patch);
                    }
                    if v & 4 != 0 && matches!(j, 4 | 10) {
                        note(part, if minor { 21 } else { 20 }, 0.27, patch);
                    }
                    if v & 8 != 0 && j == 8 {
                        note(part, 10, 0.21, 1);
                    }
                }
                16..24 => {
                    let home = (j * [1, 3, 5, 7][style % 4]) % 17 < 9;
                    let degree = if home {
                        0
                    } else if minor {
                        2
                    } else {
                        5
                    };
                    note(
                        part,
                        c.degree(degree) - 12,
                        if home { 0.36 } else { 0.25 },
                        v,
                    );
                    for n in [0, 2, 4] {
                        note(part, c.degree(degree + n), 0.17, patch);
                    }
                    note(part, high, [0.17, 0.27][v], 1);
                }
                28..32 => {
                    // Both thirds: no reference mode, even with a louder third.
                    note(part, -12, 0.32, 1);
                    note(part, 7, 0.22, 0);
                    note(part, high, 0.17, patch);
                    if j == 2 || j == 13 {
                        note(
                            part,
                            if (j == 2) == (v & 1 == 0) { 4 } else { 3 },
                            if j == 2 { 0.30 } else { level },
                            patch,
                        );
                    }
                    if j == 8 {
                        note(part, 10, 0.21, 1);
                    }
                }
                _ => {
                    // The tonic bass has a fifth harmonic at 43% amplitude.
                    // Only the harmonic controls have an independent third.
                    note(
                        part,
                        -12,
                        if c.family < 28 || v == 0 { 0.37 } else { 0.46 },
                        2,
                    );
                    note(part, 7, 0.22, 0);
                    note(part, high, 0.18, patch);
                    if c.family < 28 && attack {
                        note(part, third, level, 1);
                    }
                    if j == 8 {
                        note(part, 10, 0.21, 1);
                    }
                }
            }
        }
        let peak = out.iter().fold(0_f32, |m, x| m.max(x.abs()));
        assert!(peak.is_finite() && peak > 0.);
        for x in &mut out {
            *x *= 0.85 / peak;
        }
        (rate, out)
    }
}

// Seventeen nonzero changes with no smaller period cannot match the
// eight, eleven or thirteen changes of a previous symbolic exercise.
pub fn audit() {
    let mut signatures = BTreeMap::new();
    for (i, cell) in CELLS.iter().enumerate() {
        assert_eq!(cell.len(), 17);
        let degrees: Vec<_> = cell.bytes().map(|b| usize::from(b - b'0')).collect();
        if !(16..24).contains(&i) {
            assert!(degrees.iter().all(|n| [0, 1, 3, 4].contains(n)));
        }
        for (m, scale) in [
            (7, [0, 1, 2, 3, 4, 5, 6]),
            (12, [0, 2, 4, 5, 7, 9, 11]),
            (12, [0, 2, 3, 5, 7, 8, 10]),
        ] {
            let steps: Vec<_> = (0..17)
                .map(|j| {
                    let d: i32 = scale[degrees[(j + 1) % 17]] - scale[degrees[j]];
                    d.rem_euclid(m)
                })
                .collect();
            assert!(!steps.contains(&0));
            assert!(steps.iter().any(|&x| x != steps[0]));
            for j in 0..17 {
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
        assert_eq!(ids.len(), 13344);
    }
}
